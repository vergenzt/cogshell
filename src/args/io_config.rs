use std::ops::BitOr;

use super::markers::MarkerConfig;

use serde::Deserialize;

/// The final options used to process a file, after layering
#[derive(Debug, Clone)]
pub struct IOConfig {
    /// Shell code lines to run once per file (in the same shell) before the first block
    pub prologue: Vec<Vec<u8>>,
    /// Append this to each non-blank line of generated output
    pub suffix: Vec<u8>,
    /// The markers delimiting CogShell blocks
    pub markers: MarkerConfig,
    /// Append a checksum after each output end marker
    pub output_checksums: bool,
    /// Raise error if an existing checksum doesn't match its output
    pub verify_checksums: bool,
}

impl Default for IOConfig {
    fn default() -> Self {
        Self {
            prologue: vec![],
            suffix: vec![],
            markers: MarkerConfig::default(),
            output_checksums: true,
            verify_checksums: true,
        }
    }
}

/// One source of options, to be layered on top of others (see [`IOConfig`])
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct IOConfigLayer {
    pub prologue: Vec<Vec<u8>>,
    pub suffix: Option<Vec<u8>>,
    pub markers: Option<MarkerConfig>,
    pub output_checksums: Option<bool>,
    pub verify_checksums: Option<bool>,
}

impl From<Option<IOConfigLayer>> for IOConfigLayer {
    fn from(value: Option<IOConfigLayer>) -> Self {
        value.unwrap_or(Self::default())
    }
}

impl BitOr<IOConfigLayer> for IOConfigLayer {
    type Output = IOConfigLayer;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self::Output {
            prologue: [self.prologue, rhs.prologue].concat(),
            suffix: rhs.suffix.or(self.suffix),
            markers: rhs.markers.or(self.markers),
            output_checksums: rhs.output_checksums.or(self.output_checksums),
            verify_checksums: rhs.verify_checksums.or(self.verify_checksums),
        }
    }
}

impl BitOr<IOConfigLayer> for IOConfig {
    type Output = IOConfig;
    fn bitor(self, rhs: IOConfigLayer) -> Self::Output {
        Self::Output {
            prologue: [self.prologue, rhs.prologue].concat(),
            suffix: rhs.suffix.unwrap_or(self.suffix),
            markers: rhs.markers.unwrap_or(self.markers),
            output_checksums: rhs.output_checksums.unwrap_or(self.output_checksums),
            verify_checksums: rhs.verify_checksums.unwrap_or(self.verify_checksums),
        }
    }
}
