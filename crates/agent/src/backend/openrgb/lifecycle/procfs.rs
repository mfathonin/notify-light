//! Resolve a loopback listener to an actual OpenRGB executable, not a comm name.
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader},
    net::SocketAddr,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
};
use super::Result;

pub struct Listener {
    pub inode: String,
    pub busy: bool,
}

pub fn listener(endpoint: SocketAddr) -> Result<Listener> {
    let SocketAddr::V4(address) = endpoint else {
        return Err("process inspection currently requires IPv4 loopback".into());
    };
    let key = format!("{:08X}:{:04X}", u32::from_le_bytes(address.ip().octets()), address.port());
    let wildcard = format!("00000000:{:04X}", address.port());
    let file = File::open("/proc/net/tcp").map_err(|e| format!("cannot inspect TCP listeners: {e}"))?;
    let mut inode = None;
    let mut busy = false;
    for line in BufReader::new(file).lines().skip(1) {
        let line = line.map_err(|e| e.to_string())?;
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 10 {
            return Err("invalid TCP metadata".into());
        }
        if fields[1] == wildcard && fields[3] == "0A" {
            return Err("wildcard listener is not eligible for lifecycle management; bind OpenRGB to loopback".into());
        }
        if fields[1] != key {
            continue;
        }
        match fields[3] {
            "0A" => {
                if inode.replace(fields[9].to_owned()).is_some() || fields[9] == "0" {
                    return Err("ambiguous SDK listener".into());
                }
                // A queued connection is also activity.
                busy |= fields[4].split_once(':').is_none_or(|(_, rx)| rx != "00000000");
            }
            "06" | "07" => (), // TIME_WAIT / CLOSED: no active peer.
            _ => busy = true,
        }
    }
    Ok(Listener { inode: inode.ok_or("no exact loopback SDK listener found; start OpenRGB separately")?, busy })
}

pub fn rooted(directory: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()))
}

pub fn state(path: &Path) -> Result<char> {
    let stat = fs::read_to_string(path.join("stat")).map_err(|e| format!("process disappeared or is inaccessible: {e}"))?;
    stat.rsplit_once(") ")
        .and_then(|(_, fields)| fields.chars().next())
        .ok_or_else(|| "invalid process state".into())
}

pub fn owns_listener(path: &Path, inode: &str) -> Result<bool> {
    let executable = fs::read_link(path.join("exe")).map_err(|e| format!("cannot inspect process executable: {e}"))?;
    if executable.file_name().and_then(|s| s.to_str()) != Some("openrgb") {
        return Ok(false);
    }
    let expected = format!("socket:[{inode}]");
    for fd in fs::read_dir(path.join("fd")).map_err(|e| format!("cannot inspect process sockets: {e}"))? {
        let fd = fd.map_err(|e| e.to_string())?;
        match fs::read_link(fd.path()) {
            Ok(link) if link.as_os_str() == std::ffi::OsStr::new(&expected) => return Ok(true),
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(false)
}

pub fn find(inode: &str) -> Result<(i32, File)> {
    let mut found = None;
    for entry in fs::read_dir("/proc").map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else { continue };
        // Pin the proc directory, so subsequent reads cannot follow a recycled PID.
        let Ok(directory) = File::open(entry.path()) else { continue };
        let path = rooted(&directory);
        if owns_listener(&path, inode).unwrap_or(false) {
            if found.replace((pid, directory)).is_some() {
                return Err("multiple OpenRGB processes own the listener".into());
            }
        }
    }
    found.ok_or_else(|| "no accessible OpenRGB executable owns the exact SDK listener".into())
}
