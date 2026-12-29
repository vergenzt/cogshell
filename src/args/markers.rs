use std::{
    fmt::{self, Display},
    ops::Deref,
    str::FromStr,
};

use serde::Deserialize;

pub const DEFAULT_MARKERS: &str = "[[[cogsh ]]] [[[end]]]";

/// Strings indicating start of program, end of program, and end of output
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MarkerConfig([Vec<u8>; 3]);

impl MarkerConfig {
    /// Validate and construct a marker config: markers must be non-empty, contain no whitespace,
    /// be distinct, and not be prefixes of each other.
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
        for (i, m) in markers.iter().enumerate() {
            for (j, m2) in markers.iter().enumerate() {
                if i != j && m.starts_with(m2) {
                    return Err(format!(
                        "markers must not be prefixes of each other ({:?} starts with {:?})",
                        String::from_utf8_lossy(m),
                        String::from_utf8_lossy(m2),
                    ));
                }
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
        assert!("{{ }} {{end}}".parse::<MarkerConfig>().is_err());
        assert!("<<start >> <<".parse::<MarkerConfig>().is_err());
        assert!("ab b abc".parse::<MarkerConfig>().is_err());
    }

    #[test]
    fn non_utf8_markers() {
        let m = MarkerConfig::from_bytes(b" <\xff\t>>\n<<end>> ").unwrap();
        assert_eq!(m[0], b"<\xff");
        assert_eq!(m[1], b">>");
        assert_eq!(m[2], b"<<end>>");
    }
}
