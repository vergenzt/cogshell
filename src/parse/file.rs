use std::io;
use std::ops::Deref;

use regex::bytes::Regex;

use super::block::Block;
use super::errors::{ParseError, ParseErrorKind};
use super::marker::MarkerKind;
use crate::args::RunConfig;
use crate::args::io::{FileOrStream, In};
use crate::parse::{BlockMarkers, LinesIndex, MarkerInst, Span};

#[derive(Debug)]
pub struct LoadedFile {
    /// The filename or input stream containing CogShell block(s)
    pub source: FileOrStream<In>,
    /// The original content of the source
    pub content: Vec<u8>,
    /// Line offsets of `content`
    pub lines: LinesIndex,
}

impl LoadedFile {
    pub fn load_from(source: FileOrStream<In>) -> io::Result<Self> {
        let mut content = vec![];
        source.open()?.read_to_end(&mut content)?;
        Ok(Self::from_content(source, content))
    }

    pub fn from_content(source: FileOrStream<In>, content: Vec<u8>) -> Self {
        let lines = LinesIndex::new(&content);
        Self {
            source,
            content,
            lines,
        }
    }
}

#[derive(Debug)]
pub struct ParsedFile<'a> {
    /// The loaded file which was parsed
    pub loaded_file: &'a LoadedFile,
    /// The CogShell code blocks parsed from the file
    pub blocks: Vec<Block<'a>>,
    /// Non-fatal problems found while parsing (e.g. checksum mismatches when validation is disabled)
    pub warnings: Vec<ParseError<'a>>,
}

impl Deref for ParsedFile<'_> {
    type Target = LoadedFile;

    fn deref(&self) -> &Self::Target {
        self.loaded_file
    }
}

/// Build a regex matching any of the markers, with capture group `m{i}` for marker `i`.
/// Longer markers are tried first so that e.g. `[[[end]]]` wins over `]]]` (were they to start at the same offset).
fn markers_regex(config: &RunConfig) -> Regex {
    let mut order: Vec<usize> = (0..3).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(config.markers[i].len()));
    let alternatives: Vec<String> = order
        .into_iter()
        .map(|i| {
            // (markers may not be UTF-8, so escape every byte)
            let escaped: String = config.markers[i]
                .iter()
                .map(|b| format!(r"\x{b:02x}"))
                .collect();
            format!("(?<m{i}>{escaped})")
        })
        .collect();
    Regex::new(&format!("(?-u){}", alternatives.join("|"))).unwrap()
}

impl<'a> ParsedFile<'a> {
    #[allow(clippy::result_large_err)] // (returned at most once per file)
    pub fn parse(
        loaded_file: &'a LoadedFile,
        config: &'a RunConfig,
    ) -> Result<ParsedFile<'a>, ParseError<'a>> {
        let err = |kind| ParseError {
            kind,
            ctx: loaded_file,
            markers: &config.markers,
        };
        let markers_re = markers_regex(config);

        let mut blocks: Vec<Block> = Vec::new();
        let mut warnings = Vec::new();
        let mut state: Vec<MarkerInst> = Vec::with_capacity(3);

        for caps in markers_re.captures_iter(&loaded_file.content) {
            let mat = caps.get_match();
            let kind: MarkerKind = (0..3)
                .find(|i| caps.name(&format!("m{i}")).is_some())
                .unwrap()
                .into();
            let span = Span {
                start: loaded_file.lines.loc(mat.start()),
                end: loaded_file.lines.loc(mat.end()),
            };
            let marker = MarkerInst { kind, span };

            if kind as usize != state.len() {
                return Err(err(ParseErrorKind::UnexpectedMarker {
                    found: marker,
                    open: state,
                }));
            }
            state.push(marker);

            // check for complete marker set
            if let [prog_beg, prog_end, outp_end] = state[..] {
                state.clear();
                let markers = BlockMarkers {
                    prog_beg,
                    prog_end,
                    outp_end,
                };
                let (block, checksum_mismatch) = Block::parse(loaded_file, markers).map_err(err)?;
                if let Some(kind) = checksum_mismatch {
                    if config.checksums_validate_in {
                        return Err(err(kind));
                    }
                    warnings.push(err(kind));
                }
                blocks.push(block);
            }
        }

        // unmatched markers left over
        if !state.is_empty() {
            return Err(err(ParseErrorKind::UnexpectedEof { open: state }));
        }

        Ok(ParsedFile {
            loaded_file,
            blocks,
            warnings,
        })
    }
}
