use std::{
    fmt::{self, Display},
    ops::Deref,
    str::FromStr,
};

use crate::args::Args;

pub const DEFAULT_MARKERS: &str = "[[[cogsh ]]] [[[end]]]";

/// Strings indicating start of program, end of program, and end of output
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerConfig([Vec<u8>; 3]);

impl MarkerConfig {
    /// Validate and construct a marker config: markers must be non-empty, contain no whitespace,
    /// and be distinct.
    pub fn new(markers: [Vec<u8>; 3]) -> Result<Self, String> {
        for (i, m) in markers.iter().enumerate() {
            if m.is_empty() {
                return Err("markers cannot be empty".into());
            }
            if m.iter().any(u8::is_ascii_whitespace) {
                return Err("markers cannot contain whitespace".into());
            }
            if markers[..i].contains(m) {
                return Err(format!(
                    "markers must be distinct (got {:?} twice)",
                    String::from_utf8_lossy(m)
                ));
            }
        }
        Ok(Self(markers))
    }
}

impl Default for MarkerConfig {
    fn default() -> Self {
        DEFAULT_MARKERS.parse().unwrap()
    }
}

impl MarkerConfig {
    /// Parse whitespace-separated markers, which may be in any ASCII-compatible encoding
    pub fn from_bytes(s: &[u8]) -> Result<Self, String> {
        let parts: Vec<Vec<u8>> = s
            .split(u8::is_ascii_whitespace)
            .filter(|p| !p.is_empty())
            .map(<[u8]>::to_vec)
            .collect();
        match <[Vec<u8>; 3]>::try_from(parts) {
            Ok(arr) => Self::new(arr),
            Err(parts) => Err(format!(
                "expected exactly 3 space-separated markers, got {}",
                parts.len()
            )),
        }
    }
}

impl FromStr for MarkerConfig {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_bytes(s.as_bytes())
    }
}

impl Display for MarkerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = &self.0;
        let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        write!(f, "{} {} {}", s(a), s(b), s(c))
    }
}

impl Deref for MarkerConfig {
    type Target = [Vec<u8>; 3];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Configurable attributes for CogShell execution
#[derive(Debug, Clone)]
pub struct Config {
    /// Whether to protect output in CogShell'd files from accidental modification by including a checksum after the
    /// output end marker. (Existing checksums are always verified.)
    pub output_checksums: bool,
    /// Suffix to append to each non-blank output line
    pub output_line_suffix: Vec<u8>,
    /// Shell lines which will be run (once per file) before the first block
    pub prologue: Vec<Vec<u8>>,
    /// Strings indicating start of program, end of program, and end of output
    pub markers: MarkerConfig,
}

impl From<&Args> for Config {
    fn from(args: &Args) -> Self {
        Self {
            output_checksums: args.checksum,
            output_line_suffix: args.suffix.clone(),
            prologue: args.prologue.clone(),
            markers: args.markers.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_markers() {
        let m = MarkerConfig::default();
        assert_eq!(m[0], b"[[[cogsh");
        assert_eq!(m[1], b"]]]");
        assert_eq!(m[2], b"[[[end]]]");
        assert_eq!(m.to_string(), DEFAULT_MARKERS);
    }

    #[test]
    fn invalid_markers() {
        assert!("a b".parse::<MarkerConfig>().is_err());
        assert!("a b c d".parse::<MarkerConfig>().is_err());
        assert!("a b a".parse::<MarkerConfig>().is_err());
    }

    #[test]
    fn non_utf8_markers() {
        let m = MarkerConfig::from_bytes(b" <\xff\t>>\n<<end>> ").unwrap();
        assert_eq!(m[0], b"<\xff");
        assert_eq!(m[1], b">>");
        assert_eq!(m[2], b"<<end>>");
    }
}
