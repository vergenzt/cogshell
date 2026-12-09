use std::fmt::{self, Display};
use std::io;

/// Top-level error type; all errors are ultimately reported to the user as a message
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Msg(String),
    /// An already-formatted diagnostic, printed verbatim
    Report(String),
}

impl Error {
    pub fn msg(s: impl Into<String>) -> Self {
        Self::Msg(s.into())
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "error: {e}"),
            Self::Msg(s) => write!(f, "error: {}", s.trim_end()),
            Self::Report(s) => f.write_str(s.trim_end()),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
