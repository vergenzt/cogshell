use indexmap::IndexMap;
use relative_path::RelativePathBuf;
use serde::Deserialize;

use crate::args::IOConfigLayer;

/// A loaded config file: options for every file, plus per-path overrides
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ConfigFileContents {
    #[serde(flatten)]
    /// Top-level default config
    pub root_config: IOConfigLayer,

    #[serde(rename = "path")]
    /// Per-path config, in a stable order
    pub path_configs: IndexMap<ConfigFilePath, ConfigFilePathConfig>,
}

/// Path to a file to be handled by cogshell, as specified in a config file.
/// Must be relative, and must use forward slash separators.
type ConfigFilePath = RelativePathBuf;

/// The contents of one `[path."..."]` table
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ConfigFilePathConfig {
    #[serde(flatten)]
    /// Config layer for just this path
    pub config: IOConfigLayer,

    /// Where to write this file's result instead of modifying it in place
    pub output: Option<ConfigFilePath>,
}

impl ConfigFileContents {
    /// The files named in the config, to process when none are given on the command line
    pub fn named_relative_paths(&self) -> impl Iterator<Item = &ConfigFilePath> {
        self.path_configs.keys()
    }
}
