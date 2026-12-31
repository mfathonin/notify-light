//! Temporary interruption handling for explicit, foreground hardware sessions.
use std::sync::atomic::{AtomicBool, Ordering};

static CANCELLED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::{
        ffi::{c_int, c_void},
        fs::{File, OpenOptions},
        io::{self, Read},
        os::{
            fd::AsRawFd,
            unix::{fs::OpenOptionsExt, net::UnixStream},
        },
        sync::{atomic::AtomicI32, OnceLock},
    };

    const SIGINT: c_int = 2;
    const SIGTERM: c_int = 15;
    const POLLIN: i16 = 1;
    // Linux open flags for the supported AMD64 target.
    const O_NOCTTY: c_int = 0x100;
    const O_NONBLOCK: c_int = 0x800;
    const MAX_COMMAND_BYTES: usize = 256;

    struct Wakeup {
        reader: UnixStream,
        writer: UnixStream,
    }

    // The sockets remain open for this single-command process, including during
    // cleanup. The signal handler never takes a lock or accesses a Rust object.
    static WAKEUP: OnceLock<Wakeup> = OnceLock::new();
    static WAKE_FD: AtomicI32 = AtomicI32::new(-1);

    extern "C" {
        fn signal(sig: c_int, handler: usize) -> usize;
        fn poll(fds: *mut PollFd, count: usize, timeout: c_int) -> c_int;
        fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
        fn __errno_location() -> *mut c_int;
    }

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: i16,
        revents: i16,
    }

    extern "C" fn cancel(_: c_int) {
        CANCELLED.store(true, Ordering::Relaxed);
        let fd = WAKE_FD.load(Ordering::Relaxed);
        if fd >= 0 {
            // SAFETY: the socket is nonblocking and kept alive until exit.
            // write is async-signal-safe. A full socket is already readable.
            // Preserve errno for the interrupted thread.
            unsafe {
                let errno = __errno_location();
                let saved = *errno;
                let byte = 1u8;
                let _ = write(fd, (&byte as *const u8).cast(), 1);
                *errno = saved;
            }
        }
    }

    pub fn install() -> Result<(), String> {
        let (reader, writer) = UnixStream::pair().map_err(|e| e.to_string())?;
        writer.set_nonblocking(true).map_err(|e| e.to_string())?;
        WAKEUP
            .set(Wakeup { reader, writer })
            .map_err(|_| "cancellation already installed")?;
        let wakeup = WAKEUP.get().ok_or("cancellation not installed")?;
        WAKE_FD.store(wakeup.writer.as_raw_fd(), Ordering::Relaxed);

        // SAFETY: the handler has the C ABI, uses lock-free atomics and an
        // async-signal-safe write. This process exits after session cleanup.
        for sig in [SIGINT, SIGTERM] {
            if unsafe { signal(sig, cancel as *const () as usize) } == usize::MAX {
                return Err("cannot install cleanup signal handler".into());
            }
        }
        Ok(())
    }

    pub fn wait(duration: std::time::Duration) {
        let Some(wakeup) = WAKEUP.get() else { return };
        let mut fd = PollFd {
            fd: wakeup.reader.as_raw_fd(),
            events: POLLIN,
            revents: 0,
        };
        // Wake immediately on SIGINT/SIGTERM while waiting to reconnect.
        let millis = duration.as_millis().min(c_int::MAX as u128) as c_int;
        unsafe {
            poll(&mut fd, 1, millis);
        }
    }

    pub struct TerminalInput {
        file: File,
    }

    impl TerminalInput {
        pub fn open() -> Result<Self, String> {
            // Open an independent, nonblocking description of stdin. Do not
            // change the shell's shared file flags, even if this process dies.
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(O_NONBLOCK | O_NOCTTY)
                .open("/proc/self/fd/0")
                .map_err(|e| format!("cannot open nonblocking terminal input: {e}"))?;
            Ok(Self { file })
        }

        /// Wait until a complete command, terminal EOF or cancellation.
        /// A partial canonical-mode read (Ctrl+D) is not a complete line.
        pub fn read_command(&mut self) -> Result<Option<String>, String> {
            self.read_line(false)
        }

        /// Read an event line, preserving a final line that is not newline-terminated.
        pub fn read_event(&mut self) -> Result<Option<String>, String> {
            self.read_line(true)
        }

        fn read_line(&mut self, preserve_eof: bool) -> Result<Option<String>, String> {
            let wakeup = WAKEUP.get().ok_or("cancellation not installed")?;
            let mut line = Vec::new();
            loop {
                if super::cancelled() {
                    return Ok(None);
                }
                let mut fds = [
                    PollFd {
                        fd: self.file.as_raw_fd(),
                        events: POLLIN,
                        revents: 0,
                    },
                    PollFd {
                        fd: wakeup.reader.as_raw_fd(),
                        events: POLLIN,
                        revents: 0,
                    },
                ];
                // SAFETY: both descriptors are live and the array is valid.
                // An indefinite wait is woken by input or the signal handler.
                let result = unsafe { poll(fds.as_mut_ptr(), fds.len(), -1) };
                if super::cancelled() || fds[1].revents != 0 {
                    return Ok(None);
                }
                if result < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(error.to_string());
                }
                if fds[0].revents == 0 {
                    continue;
                }
                // Read at most one byte to keep command boundaries without
                // buffering ahead. Nonblocking also handles a terminal flush
                // between poll readiness and the read itself.
                let mut byte = [0u8; 1];
                match self.file.read(&mut byte) {
                    Ok(0) => {
                        if preserve_eof && !line.is_empty() {
                            return String::from_utf8(line).map(Some).map_err(|e| e.to_string());
                        }
                        return Ok(None);
                    }
                    Ok(_) if byte[0] == b'\n' => {
                        return String::from_utf8(line).map(Some).map_err(|e| e.to_string());
                    }
                    Ok(_) => {
                        if line.len() == MAX_COMMAND_BYTES {
                            // Drain the rest of this malformed line so the
                            // next read starts at the following event.
                            loop {
                                if super::cancelled() {
                                    return Ok(None);
                                }
                                match self.file.read(&mut byte) {
                                    Ok(0) => break,
                                    Ok(_) if byte[0] == b'\n' => break,
                                    Ok(_) => continue,
                                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                                        let mut fds = [
                                            PollFd {
                                                fd: self.file.as_raw_fd(),
                                                events: POLLIN,
                                                revents: 0,
                                            },
                                            PollFd {
                                                fd: wakeup.reader.as_raw_fd(),
                                                events: POLLIN,
                                                revents: 0,
                                            },
                                        ];
                                        // SAFETY: both descriptors are live and the array is valid.
                                        let result =
                                            unsafe { poll(fds.as_mut_ptr(), fds.len(), -1) };
                                        if super::cancelled() || fds[1].revents != 0 {
                                            return Ok(None);
                                        }
                                        if result < 0 {
                                            let error = io::Error::last_os_error();
                                            if error.kind() == io::ErrorKind::Interrupted {
                                                continue;
                                            }
                                            return Err(error.to_string());
                                        }
                                    }
                                    Err(e) => return Err(e.to_string()),
                                }
                            }
                            return Err("terminal command exceeds 256 bytes".into());
                        }
                        line.push(byte[0]);
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                        ) =>
                    {
                        continue
                    }
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
    }
}

pub fn cancelled() -> bool {
    CANCELLED.load(Ordering::Relaxed)
}

#[cfg(target_os = "linux")]
pub use linux::{install, wait, TerminalInput};

#[cfg(not(target_os = "linux"))]
pub fn wait(duration: std::time::Duration) {
    std::thread::sleep(duration);
}

#[cfg(not(target_os = "linux"))]
pub fn install() -> Result<(), String> {
    Err("hardware sessions currently require Linux".into())
}

#[cfg(not(target_os = "linux"))]
pub struct TerminalInput;

#[cfg(not(target_os = "linux"))]
impl TerminalInput {
    pub fn open() -> Result<Self, String> {
        Err("interactive test currently requires Linux".into())
    }

    pub fn read_command(&mut self) -> Result<Option<String>, String> {
        Err("interactive test currently requires Linux".into())
    }

    pub fn read_event(&mut self) -> Result<Option<String>, String> {
        Err("agent runtime currently requires Linux".into())
    }
}
