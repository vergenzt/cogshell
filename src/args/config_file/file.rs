use std::path::{Path, PathBuf};

use crate::args::io_types::{FileOrStream, In};

use super::contents::ConfigFileContents;
use super::errors::Result;
use super::kind::ConfigFileKind;

/// A loaded instance of a config file at a particular path
pub struct ConfigFile {
    pub path: PathBuf,
    pub kind: ConfigFileKind,
    pub config: ConfigFileContents,
}

impl ConfigFile {
    pub fn named_paths(&self) -> Vec<FileOrStream<In>> {
        let parent = self.path.parent().unwrap();
        self.config
            .named_relative_paths()
            .map(|rel| rel.to_path(parent).into())
            .collect()
    }

    /// Attempts to discover and parse a config file in the given directory
    pub fn discover_in(dir: &Path) -> Result<Option<ConfigFile>> {
        ConfigFileKind::DISCOVERY_ORDER
            .iter()
            .try_for_each(|kind| kind.discover_kind_in(dir))
            .break_value()
            .transpose()
    }

    /// Tries to load config from the given path
    pub fn load_from(path: PathBuf) -> Result<ConfigFile> {
        let kind = ConfigFileKind::infer_kind(&path);
        kind.load_kind_at(path)
    }
}
