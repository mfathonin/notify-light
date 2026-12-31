//! State delivered by the server; independent of the physical renderer.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", deny_unknown_fields)]
pub enum DesiredState {
    Idle,
    Progress { percent: f64 },
    Indeterminate,
    Alert,
}

pub const TOKEN_LENGTH: usize = 64;

/// Read an enrollment or producer token from a file in an operator-owned directory.
#[cfg(unix)]
pub fn read_token(
    path: &std::path::Path,
) -> Result<[u8; TOKEN_LENGTH], Box<dyn std::error::Error>> {
    use std::{fs, io::Read, os::unix::fs::PermissionsExt};

    if !path.is_absolute() {
        return Err("token path must be absolute".into());
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
        return Err("token must be a private regular file (mode 0600 or 0400)".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take((TOKEN_LENGTH + 2) as u64)
        .read_to_end(&mut bytes)?;
    let token = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
    if token.len() != TOKEN_LENGTH
        || !token
            .iter()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err("token must be 64 lowercase hexadecimal characters".into());
    }
    Ok(token.try_into().expect("validated token length"))
}
