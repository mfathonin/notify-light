use notify_light_core::config::EditorSchema;
use std::{io::{self, Write}, process::ExitCode};

pub(in crate::cli) fn run(kind: EditorSchema) -> ExitCode {
    // Machine-readable stdout; no configuration or hardware inspection.
    match io::stdout().lock().write_all(kind.json().as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: cannot write editor schema: {error}");
            ExitCode::from(1)
        }
    }
}
