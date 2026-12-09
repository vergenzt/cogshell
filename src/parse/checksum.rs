use std::sync::LazyLock;

use base64::{Engine as _, prelude::BASE64_STANDARD};
use regex::bytes::Regex;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ChecksumKind {
    /// `(checksum: <md5 hex>)`, as written by older versions of cog
    Md5Hex,
    /// `(sum: <first 10 chars of base64 md5>)`, as written by current versions of cog
    Md5Base64Prefix10Chars,
}

impl ChecksumKind {
    fn from_label(label: &[u8]) -> Option<ChecksumKind> {
        match label {
            b"checksum" => Some(Self::Md5Hex),
            b"sum" => Some(Self::Md5Base64Prefix10Chars),
            _ => None,
        }
    }

    fn compute(self, output: &[u8]) -> String {
        let digest = md5::compute(output);
        match self {
            Self::Md5Hex => format!("{digest:x}"),
            Self::Md5Base64Prefix10Chars => {
                let mut b64 = BASE64_STANDARD.encode(digest.0);
                b64.truncate(10);
                b64
            }
        }
    }
}

static CHECKSUM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x-u)
          \A # must start immediately after the output end marker
          [\x20\t]*
          \(
            (?<kind> checksum | sum )
            :
            [\x20\t]*
            (?<hash> [a-zA-Z0-9+/=]+ )
          \)
        ",
    )
    .unwrap()
});

#[derive(Debug, Clone, Copy)]
pub struct Checksum<'a> {
    pub kind: ChecksumKind,
    pub hash: &'a [u8],
    /// Number of bytes after the output end marker occupied by the checksum (including leading whitespace)
    pub len: usize,
}

impl<'a> Checksum<'a> {
    /// Search for a checksum following a CogShell block, given the content immediately after the output end marker
    pub fn from_block_suffix(block_sfx: &'a [u8]) -> Option<Checksum<'a>> {
        let caps = CHECKSUM_RE.captures(block_sfx)?;
        let kind = ChecksumKind::from_label(caps.name("kind")?.as_bytes())?;
        let hash = caps.name("hash")?.as_bytes();
        Some(Self {
            kind,
            hash,
            len: caps.get_match().end(),
        })
    }

    /// Validate this saved checksum against the output
    pub fn matches(&self, output: &[u8]) -> bool {
        self.hash == self.kind.compute(output).as_bytes()
    }

    /// The checksum text to write after the output end marker for the given output
    pub fn format(output: &[u8]) -> String {
        format!(
            " (sum: {})",
            ChecksumKind::Md5Base64Prefix10Chars.compute(output)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let out = b"hello\nworld\n";
        let text = Checksum::format(out);
        let c = Checksum::from_block_suffix(text.as_bytes()).unwrap();
        assert_eq!(c.kind, ChecksumKind::Md5Base64Prefix10Chars);
        assert_eq!(c.len, text.len());
        assert!(c.matches(out));
        assert!(!c.matches(b"hello\n"));
    }

    #[test]
    fn hex_kind() {
        let hex = format!("{:x}", md5::compute(b"x\n"));
        let sfx = format!(" (checksum: {hex}) -->");
        let c = Checksum::from_block_suffix(sfx.as_bytes()).unwrap();
        assert_eq!(c.kind, ChecksumKind::Md5Hex);
        assert!(c.matches(b"x\n"));
        assert_eq!(&sfx[c.len..], " -->");
    }

    #[test]
    fn absent() {
        assert!(Checksum::from_block_suffix(b" -->\n(sum: abc)").is_none());
        assert!(Checksum::from_block_suffix(b"(sum: a:b)").is_none());
    }
}
