//! Linux AMD64 pidfd operations. No numeric-PID signal fallback.
use std::{
    ffi::{c_int, c_long, c_void},
    fs::File,
    io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};
use super::Result;

const PIDFD_OPEN: c_long = 434;
const PIDFD_SEND_SIGNAL: c_long = 424;
pub const STOP: c_int = 19;
pub const CONTINUE: c_int = 18;

extern "C" {
    fn syscall(number: c_long, ...) -> c_long;
    fn flock(fd: c_int, operation: c_int) -> c_int;
}

pub fn pin(pid: i32) -> Result<OwnedFd> {
    // SAFETY: Linux x86_64 syscall ABI; successful result is a new owned fd.
    let fd = unsafe { syscall(PIDFD_OPEN, pid, 0u32) };
    if fd < 0 {
        return Err(format!("pidfd_open failed: {}; Linux 5.3+ and permitted pidfd syscalls required", io::Error::last_os_error()));
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd as c_int) })
}

pub fn signal(fd: &OwnedFd, signal: c_int) -> Result<()> {
    // SAFETY: valid pinned process descriptor, null siginfo and zero flags.
    if unsafe { syscall(PIDFD_SEND_SIGNAL, fd.as_raw_fd(), signal, std::ptr::null::<c_void>(), 0u32) } < 0 {
        return Err(format!("pidfd signal failed: {}", io::Error::last_os_error()));
    }
    Ok(())
}

pub fn try_lock(directory: &File) -> Result<bool> {
    // SAFETY: valid open proc directory; LOCK_EX | LOCK_NB. The lock is
    // released by closing this open file description, including on crash.
    if unsafe { flock(directory.as_raw_fd(), 2 | 4) } == 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::WouldBlock {
        Ok(false)
    } else {
        Err(format!("cannot lock OpenRGB process: {error}"))
    }
}
