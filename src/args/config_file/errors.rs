use std::{io, path::PathBuf};

use super::kind::ConfigFileKind;

pub type Result<T> = std::result::Result<T, Error>;

/// Config loading errors
pub enum Error {
    FileNotFound(io::Error),
    FileDoesNotContainConfig(PathBuf, ConfigFileKind),
    TomlParse(toml::de::Error),
    IO(io::Error),
}
