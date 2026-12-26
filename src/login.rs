//! The Startup shortcut must not allocate a console, even briefly.
#![windows_subsystem = "windows"]

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

fn main() -> std::io::Result<std::process::ExitCode> {
    let cli = std::env::current_exe()?.with_file_name("nitrosense.exe");
    // The CLI owns preference checks, UAC and the single power worker.
    let status = Command::new(cli)
        .arg("--login")
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(if status.success() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    })
}
