//! Opt-in external OpenRGB process lifecycle. Neither installs nor starts OpenRGB.
mod linux;
mod procfs;

use std::{fs::File, net::SocketAddr, os::fd::OwnedFd, thread, time::{Duration, Instant}};
pub type Result<T> = std::result::Result<T, String>;

pub struct Process {
    pub pid: i32,
    directory: File,
    pinned: OwnedFd,
    endpoint: SocketAddr,
    inode: String,
}

impl Process {
    pub fn discover(endpoint: SocketAddr) -> Result<Self> {
        let listener = procfs::listener(endpoint)?;
        let (pid, directory) = procfs::find(&listener.inode)?;
        let pinned = linux::pin(pid)?;
        let process = Self { pid, directory, pinned, endpoint, inode: listener.inode };
        process.inspect()?;
        Ok(process)
    }

    fn inspect(&self) -> Result<(char, bool)> {
        let path = procfs::rooted(&self.directory);
        let state = procfs::state(&path)?;
        let listener = procfs::listener(self.endpoint)?;
        if listener.inode != self.inode || !procfs::owns_listener(&path, &self.inode)? {
            return Err("OpenRGB identity or listener changed; rediscover before continuing".into());
        }
        if !matches!(state, 'R' | 'S' | 'D' | 'I' | 'T') {
            return Err(format!("OpenRGB process state {state} is not eligible"));
        }
        Ok((state, listener.busy))
    }

    pub fn status(&self) -> Result<(char, bool, bool)> {
        let (state, busy) = self.inspect()?;
        let locked = !linux::try_lock(&self.directory)?;
        // Status never changes the process state. Its temporary lock is released
        // when this inspection handle is dropped by the caller.
        Ok((state, locked, busy))
    }

    pub fn lock(self) -> Result<Locked> {
        if !linux::try_lock(&self.directory)? {
            return Err("OpenRGB is busy with another notify-light session".into());
        }
        self.inspect()?;
        Ok(Locked(self))
    }
}

pub struct Locked(Process);

impl Locked {
    pub fn suspended(&self) -> Result<bool> {
        Ok(self.0.inspect()?.0 == 'T')
    }

    pub fn resume(&self) -> Result<()> {
        if !self.suspended()? {
            return Ok(());
        }
        linux::signal(&self.0.pinned, linux::CONTINUE)?;
        self.wait_state(false)
    }

    pub fn suspend(&self) -> Result<()> {
        if self.suspended()? {
            return Ok(());
        }
        // Wait for the SDK peer to finish consuming queued TCP data and close.
        // This is not an acknowledgement of physical LED output.
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let (_, busy) = self.0.inspect()?;
            if !busy {
                break;
            }
            if Instant::now() >= deadline {
                return Err("SDK connections remain active; leaving OpenRGB running".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
        // Re-check after a small settling window; never stop an active listener.
        thread::sleep(Duration::from_millis(100));
        if self.0.inspect()?.1 {
            return Err("SDK activity detected; leaving OpenRGB running".into());
        }
        linux::signal(&self.0.pinned, linux::STOP)?;
        self.wait_state(true)
    }

    fn wait_state(&self, suspended: bool) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if self.suspended()? == suspended {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("OpenRGB state transition not confirmed; inspect process before retrying".into());
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}
