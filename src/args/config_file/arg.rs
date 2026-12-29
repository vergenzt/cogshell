use std::{env::current_dir, path::PathBuf};

use super::errors::{Error, Result};
use super::file::ConfigFile;

/// Which config to use, as requested on the command line
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ConfigFileArg {
    /// Search the current directory
    #[default]
    Discover,
    /// `--config CFGPATH`
    Path(PathBuf),
    /// `--no-config`
    Disabled,
}

impl ConfigFileArg {
    pub fn resolve(self) -> Result<Option<ConfigFile>> {
        match self {
            ConfigFileArg::Discover => {
                let cwd = current_dir().map_err(Error::IO)?;
                ConfigFile::discover_in(&cwd)
            }
            ConfigFileArg::Path(path) => ConfigFile::load_from(path).map(Some),
            ConfigFileArg::Disabled => Ok(None),
        }
    }
}
