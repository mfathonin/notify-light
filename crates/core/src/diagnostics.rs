//! Passive, read-only host diagnostics. Never start OpenRGB or query hardware.

use std::{env, fs, path::Path};

pub struct HostInfo {
    pub os: &'static str,
    pub arch: &'static str,
    pub openrgb_on_path: bool,
}

impl HostInfo {
    pub fn collect() -> Self {
        Self {
            os: env::consts::OS,
            arch: env::consts::ARCH,
            openrgb_on_path: env::var_os("PATH")
                .map(|path| {
                    env::split_paths(&path).any(|dir| is_executable(&dir.join("openrgb")))
                })
                .unwrap_or(false),
        }
    }

    pub fn supported_target(&self) -> bool {
        self.os == "linux" && self.arch == "x86_64"
    }
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }

    #[cfg(not(unix))]
    {
        false
    }
}
