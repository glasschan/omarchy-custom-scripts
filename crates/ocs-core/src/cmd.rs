//! Thin wrappers around external commands.
//!
//! Everything goes through Command with explicit argument vectors: no shell,
//! no word splitting, no sed replacement surprises. The bash scripts
//! interpolated values into shell strings, which is how the clipboard-manager
//! bug (an ampersand in a sed replacement expanding to the whole match)
//! happened.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Locate an executable on PATH.
pub fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

/// Run a command, inheriting stdio. Returns None when the program is missing.
pub fn run(program: &str, args: &[&str]) -> Option<std::process::ExitStatus> {
    Command::new(program).args(args).status().ok()
}

/// Run a command and capture stdout. Returns None when the program is missing;
/// a non-zero exit status still yields whatever was printed.
pub fn capture(program: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let mut output = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut output);
    }
    let _ = child.wait();
    Some(output)
}

/// Run a command and report whether it exited successfully.
pub fn succeeded(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// True when the program exists on PATH.
pub fn exists(program: &str) -> bool {
    which(program).is_some()
}
