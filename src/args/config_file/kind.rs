use std::{
    fs::read_to_string,
    io::ErrorKind,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use super::errors::{Error, Result};
use super::file::ConfigFile;

#[derive(Debug, Default, Clone, Copy)]
pub enum ConfigFileKind {
    #[default]
    Cogshell,
    CargoToml,
    PyprojectToml,
}

impl ConfigFileKind {
    /// The order in which these config file kinds are checked
    pub const DISCOVERY_ORDER: &[ConfigFileKind] = &[
        ConfigFileKind::Cogshell,
        ConfigFileKind::CargoToml,
        ConfigFileKind::PyprojectToml,
    ];

    /// The file basename sought for each config type during discovery
    pub fn discovery_filename(&self) -> &str {
        match self {
            ConfigFileKind::Cogshell => ".cogshell.toml",
            ConfigFileKind::CargoToml => "Cargo.toml",
            ConfigFileKind::PyprojectToml => "pyproject.toml",
        }
    }

    /// Find the [`ConfigFileKind`] whose [`Self::discovery_filename`] matches the
    /// [`Path::file_name`] of the given path, falling back to [`Self::default`] if none matches.
    pub fn infer_kind(for_path: &Path) -> Self {
        Self::infer_kind_exact(for_path).unwrap_or_default()
    }

    /// Find the [`ConfigFileKind`] whose [`Self::discovery_filename`] matches the
    /// [`Path::file_name`] of the given path.
    fn infer_kind_exact(for_path: &Path) -> Option<Self> {
        let name = for_path.file_name()?.to_str()?;
        Self::DISCOVERY_ORDER
            .iter()
            .find(|kind| name == kind.discovery_filename())
            .copied()
    }

    /// Gets the key-path to cogshell-relevant config
    fn config_keypath(&self) -> &[&str] {
        match self {
            ConfigFileKind::Cogshell => &[],
            ConfigFileKind::CargoToml => &["package", "metadata", "cogshell"],
            ConfigFileKind::PyprojectToml => &["tool", "cogshell"],
        }
    }

    /// Error handler to immediately exit discovery if an existing cogshell config file has a load
    /// or parse error
    fn handle_discovery_error(self, e: Error) -> ControlFlow<Error> {
        match e {
            Error::FileNotFound(_) => ControlFlow::Continue(()),
            _ if matches!(self, Self::Cogshell) => ControlFlow::Break(e),
            _ => ControlFlow::Continue(()),
        }
    }

    /// Search for one kind of config file, with flow control for how to handle the result
    pub fn discover_kind_in(self, dir: &Path) -> ControlFlow<Result<ConfigFile>> {
        let path = dir.join(self.discovery_filename());
        match self.load_kind_at(path) {
            Ok(config_file) => ControlFlow::Break(Ok(config_file)),
            Err(e) => self.handle_discovery_error(e).map_break(Err),
        }
    }

    /// Attempt to load and parse one kind of config file at the given path
    pub fn load_kind_at(self, path: PathBuf) -> Result<ConfigFile> {
        let config_str = match read_to_string(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Error::FileNotFound(e))?,
            Err(e) => Err(Error::IO(e))?,
            Ok(s) => s,
        };
        let config_parsed: toml::Table = toml::from_str(&config_str).map_err(Error::TomlParse)?;
        self.config_in(config_parsed, path)
    }

    /// Check for presence of this kind's config in the given table, and if it exists, returns
    /// [`ControlFlow::Break`] with the result of attempting to convert it into
    /// [`ConfigFileContents`].
    fn config_in(self, file: toml::Table, path: PathBuf) -> Result<ConfigFile> {
        let config_toml = self.config_root_in(file, &path)?;
        let config = config_toml.try_into().map_err(Error::TomlParse)?;
        let kind = self;
        Ok(ConfigFile { path, kind, config })
    }

    /// Get the cogshell config table from the given whole file, if present
    fn config_root_in(self, file: toml::Table, path: &Path) -> Result<toml::Table> {
        let mut table = file;
        for key in self.config_keypath() {
            match table.remove(*key) {
                Some(toml::Value::Table(inner_table)) => {
                    table = inner_table;
                }
                Some(_) | None => {
                    return Err(Error::FileDoesNotContainConfig(path.to_owned(), self));
                }
            }
        }
        Ok(table)
    }
}
