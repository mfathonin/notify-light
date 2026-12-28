//! Temporary interruption handling for explicit, foreground hardware sessions.
use std::sync::atomic::{AtomicBool, Ordering};

static CANCELLED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::ffi::c_int;

    const SIGINT: c_int = 2;
    const SIGTERM: c_int = 15;

    extern "C" {
        fn signal(sig: c_int, handler: usize) -> usize;
        fn poll(fds: *mut PollFd, count: usize, timeout: c_int) -> c_int;
    }

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: i16,
        revents: i16,
    }

    extern "C" fn cancel(_: c_int) {
        CANCELLED.store(true, Ordering::Relaxed);
    }

    pub fn install() -> Result<(), String> {
        // SAFETY: the handler has the C ABI and only stores a lock-free atomic.
        // This is a single-command process; it exits after cleanup.
        for sig in [SIGINT, SIGTERM] {
            if unsafe { signal(sig, cancel as *const () as usize) } == usize::MAX {
                return Err("cannot install cleanup signal handler".into());
            }
        }
        Ok(())
    }

    pub fn input_ready() -> Result<bool, String> {
        let mut fd = PollFd { fd: 0, events: 1, revents: 0 };
        // SAFETY: valid pollfd storage for the duration of the call.
        let result = unsafe { poll(&mut fd, 1, 200) };
        if result < 0 && !super::cancelled() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(result > 0)
    }
}

pub fn cancelled() -> bool {
    CANCELLED.load(Ordering::Relaxed)
}

#[cfg(target_os = "linux")]
pub use linux::{input_ready, install};

#[cfg(not(target_os = "linux"))]
pub fn install() -> Result<(), String> {
    Err("hardware sessions currently require Linux".into())
}

#[cfg(not(target_os = "linux"))]
pub fn input_ready() -> Result<bool, String> {
    Err("interactive test currently requires Linux".into())
}
