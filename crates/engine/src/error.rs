use std::path::PathBuf;

/// Errors the engine reports to the UI.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {path}: {message}")]
    Read { path: PathBuf, message: String },
    #[error("cannot decode {path}: {message}")]
    Decode { path: PathBuf, message: String },
    #[error("audio output: {0}")]
    Output(String),
    #[error("no track at position {0}")]
    NoTrack(usize),
    #[error("cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;
