//! Backend-neutral lifecycle coordination for finite foreground sessions.
//! Only OpenRGB implements process control today; future backends can retain
//! their output without acquiring a local process lease.
use notify_light_core::config::{BackendKind, Config, IdlePolicy, Lifecycle, Management, Result};
use std::net::SocketAddr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    List,
    Status,
    Suspend,
    Resume,
}

pub struct Report {
    pub pid: i32,
    pub state: char,
    pub busy: bool,
    pub sdk_activity: bool,
}

pub fn policy(config: &Config, endpoint: SocketAddr) -> Lifecycle {
    config
        .backends
        .values()
        .find(|backend| backend.endpoint == endpoint)
        .map(|backend| match backend.kind {
            BackendKind::Openrgb => backend.lifecycle,
        })
        .unwrap_or_default()
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use super::openrgb::lifecycle::{Locked, Process};

pub struct SessionLease {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    lock: Option<Locked>,
    suspend_after: bool,
}

impl SessionLease {
    pub fn acquire(endpoint: SocketAddr, lifecycle: Lifecycle, writes: bool) -> Result<Self> {
        let suspend_after = writes && lifecycle.idle_policy == IdlePolicy::Suspend;
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            let lock = if lifecycle.management == Management::External {
                let lock = Process::discover(endpoint)?.lock()?;
                if lock.suspended()? {
                    if !suspend_after {
                        return Err("OpenRGB is suspended; use nlight backend resume before accessing the SDK".into());
                    }
                    lock.resume()?;
                    eprintln!("OpenRGB resumed for activity.");
                }
                Some(lock)
            } else {
                None
            };
            Ok(Self { lock, suspend_after })
        }
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        {
            let _ = endpoint;
            if lifecycle.management == Management::External {
                return Err("external lifecycle requires Linux AMD64".into());
            }
            Ok(Self { suspend_after })
        }
    }

    /// Only called after the SDK session has been dropped. Never signal on Drop:
    /// a crash releases the lease but leaves the process available for recovery.
    pub fn finish(self) -> Result<()> {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if self.suspend_after {
            if let Some(lock) = &self.lock {
                lock.suspend()?;
                eprintln!("OpenRGB suspended after activity.");
            }
        }
        Ok(())
    }
}

pub fn status(endpoint: SocketAddr) -> Result<Report> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let process = Process::discover(endpoint)?;
        let (state, busy, sdk_activity) = process.status()?;
        Ok(Report { pid: process.pid, state, busy, sdk_activity })
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        let _ = endpoint;
        Err("process inspection requires Linux AMD64".into())
    }
}

pub fn control(endpoint: SocketAddr, lifecycle: Lifecycle, operation: Operation) -> Result<()> {
    if lifecycle.management != Management::External {
        return Err("process control requires explicit lifecycle management = \"external\"".into());
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let lock = Process::discover(endpoint)?.lock()?;
        match operation {
            Operation::Suspend => lock.suspend(),
            Operation::Resume => lock.resume(),
            _ => Err("invalid lifecycle operation".into()),
        }
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        let _ = (endpoint, operation);
        Err("external lifecycle requires Linux AMD64".into())
    }
}
