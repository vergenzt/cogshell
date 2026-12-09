use std::io;
use std::ops::Deref;

use regex::bytes::Regex;

use super::block::Block;
use super::errors::{ParseError, ParseErrorKind};
use super::marker::MarkerKind;
use crate::args::io::{FileOrStream, In};
use crate::config::Config;
use crate::parse::{BlockMarkers, LineIndex, MarkerInst, Span};

#[derive(Debug)]
pub struct FileContext<'a> {
    /// The filename or input stream containing CogShell block(s)
    pub source: FileOrStream<In>,
    /// The original content of the source
    pub content: Vec<u8>,
    /// Line offsets of `content`
    pub lines: LineIndex,
    /// Config used to parse the source
    pub config: &'a Config,
}

impl<'a> FileContext<'a> {
    pub fn new(source: FileOrStream<In>, config: &'a Config) -> io::Result<Self> {
        let mut content = vec![];
        source.open()?.read_to_end(&mut content)?;
        Ok(Self::from_content(source, content, config))
    }

    pub fn from_content(source: FileOrStream<In>, content: Vec<u8>, config: &'a Config) -> Self {
        let lines = LineIndex::new(&content);
        Self {
            source,
            content,
            lines,
            config,
        }
    }
}

#[derive(Debug)]
pub struct File<'a> {
    /// The context used to parse the file
    pub ctx: &'a FileContext<'a>,
    /// The CogShell code blocks parsed from the file
    pub blocks: Vec<Block<'a>>,
}

impl<'a> Deref for File<'a> {
    type Target = FileContext<'a>;

    fn deref(&self) -> &Self::Target {
        self.ctx
    }
}

/// Build a regex matching any of the markers, with capture group `m{i}` for marker `i`.
/// Longer markers are tried first so that e.g. `[[[end]]]` wins over `]]]` (were they to start at the same offset).
fn markers_regex(config: &Config) -> Regex {
    let mut order: Vec<usize> = (0..3).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(config.markers[i].len()));
    let alternatives: Vec<String> = order
        .into_iter()
        .map(|i| {
            let escaped: String = config.markers[i]
                .iter()
                .map(|b| format!(r"\x{b:02x}"))
                .collect();
            format!("(?<m{i}>{escaped})")
        })
        .collect();
    Regex::new(&format!("(?-u){}", alternatives.join("|"))).unwrap()
}

impl<'a> File<'a> {
    pub fn parse(ctx: &'a FileContext<'a>) -> Result<File<'a>, ParseError<'a>> {
        let err = |kind| ParseError { kind, ctx };
        let markers_re = markers_regex(ctx.config);

        let mut blocks: Vec<Block> = Vec::new();
        let mut state: Vec<MarkerInst> = Vec::with_capacity(3);

        for caps in markers_re.captures_iter(&ctx.content) {
            let mat = caps.get_match();
            let kind: MarkerKind = (0..3)
                .find(|i| caps.name(&format!("m{i}")).is_some())
                .unwrap()
                .into();
            let span = Span {
                start: ctx.lines.loc(mat.start()),
                end: ctx.lines.loc(mat.end()),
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
                let block = Block::parse(
                    ctx,
                    BlockMarkers {
                        prog_beg,
                        prog_end,
                        outp_end,
                    },
                )
                .map_err(err)?;
                blocks.push(block);
            }
        }

        // unmatched markers left over
        if !state.is_empty() {
            return Err(err(ParseErrorKind::UnexpectedEof { open: state }));
        }

        Ok(File { ctx, blocks })
    }
}
