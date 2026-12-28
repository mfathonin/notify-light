//! Build identity is embedded by the PR workflow, never inferred from a path.

pub fn preview() -> Option<(&'static str, &'static str)> {
    let pr = option_env!("NOTIFY_LIGHT_PR")?;
    let sha = option_env!("NOTIFY_LIGHT_SOURCE_SHA")?;
    if pr.is_empty() || !pr.bytes().all(|b| b.is_ascii_digit())
        || sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return None;
    }
    Some((pr, sha))
}

pub fn version() -> String {
    let base = env!("CARGO_PKG_VERSION");
    match preview() {
        Some((pr, sha)) => format!("{base}+pr.{pr}.{}", &sha[..12]),
        None => base.to_owned(),
    }
}

pub fn warn_if_preview() {
    if let Some((pr, sha)) = preview() {
        eprintln!("PREVIEW | PR #{pr} · {} — development build, not a signed release.", &sha[..12]);
    }
}
