//! Core logic for the Omarchy custom setup toolkit.
//!
//! Every module here is a faithful port of one of the retired bash scripts in
//! this repository. The port keeps the same file formats, the same state
//! directory layout and the same snapshot semantics, so a machine configured by
//! the bash scripts can still be uninstalled by this code and vice versa.

pub mod chromium;
pub mod cmd;
pub mod discovery;
pub mod fonts;
pub mod input;
pub mod keybindings;
pub mod log;
pub mod macos_input;
pub mod marker;
pub mod modules;
pub mod paths;
pub mod pkg;
pub mod runner;
pub mod snapshot;
pub mod status;
pub mod window_float;

/// Error type shared by every module.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Message(String),
}

impl Error {
    pub fn msg(message: impl Into<String>) -> Self {
        Error::Message(message.into())
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::Io(err)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(err) => write!(f, "{err}"),
            Error::Message(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Write contents to path through a temporary file and a rename.
///
/// The bash scripts used cp and heredocs, which leave a half-written file
/// behind when the process dies mid-write. A rename is atomic on the same
/// filesystem, so a reader either sees the old file or the new one, never a
/// truncated mix of both.
pub fn write_atomic(path: &std::path::Path, contents: &str) -> Result<()> {
    use std::io::Write;

    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent)?;

    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tmp".to_string());
    let tmp = parent.join(format!(".{file_name}.ocs-tmp"));

    {
        let mut handle = std::fs::File::create(&tmp)?;
        handle.write_all(contents.as_bytes())?;
        handle.sync_all()?;
    }

    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = std::fs::remove_file(&tmp);
            Err(err.into())
        }
    }
}
