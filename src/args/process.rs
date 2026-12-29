use std::ffi::OsString;

use super::config_file::arg::ConfigFileArg;

/// Options which apply to the whole run, rather than to individual files
#[derive(Debug, Clone, Default)]
pub struct ProcessArgs {
    /// Which config file to load
    pub config_file: ConfigFileArg,
    /// Return non-zero if any files changed or would change
    pub exit_code: bool,
    /// Write the name of each changed file to stdout
    pub list_changed: bool,
    /// Write a diff of each changed file to stdout, using this bash command
    pub diff: Option<OsString>,
}
