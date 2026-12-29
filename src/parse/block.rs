use std::ops::Range;

use crate::{
    parse::{Checksum, LoadedFile, MarkerInst, ParseErrorKind},
    utils::{common_ascii_prefix, is_blank, leading_whitespace},
};

#[derive(Debug, Clone, Copy)]
pub struct BlockMarkers {
    pub prog_beg: MarkerInst,
    pub prog_end: MarkerInst,
    pub outp_end: MarkerInst,
}

/// Everything needed to execute an embedded code block and splice its output back into the file
#[derive(Debug)]
pub struct Block<'a> {
    /// The markers which delimit this block
    pub markers: BlockMarkers,
    /// The (prefix-stripped, dedented) program to run, newline-terminated
    pub prog: Vec<u8>,
    /// The text to prepend to non-blank lines of output
    pub output_prefix: &'a [u8],
    /// Byte range of the previous output: whole lines between the program end marker's line and the output end
    /// marker's line
    pub output_prev: Range<usize>,
    /// Range of (0-based) line numbers occupied by the previous output
    pub output_prev_lines: Range<usize>,
    /// The checksum following the output end marker, if present (not verified; see [`Checksum::matches`])
    pub checksum: Option<Checksum<'a>>,
    /// Offset just past the output end marker and its checksum (if present)
    pub end: usize,
    /// Whether every line of the block's program (marker lines included) ends in CRLF, in which case output lines
    /// should too
    pub crlf: bool,
}

impl<'a> Block<'a> {
    /// Parse a CogShell block from matched markers. Any checksum is extracted but not verified; see
    /// [`Block::checksum_mismatch`].
    pub fn parse(ctx: &'a LoadedFile, markers: BlockMarkers) -> Result<Self, ParseErrorKind> {
        let LoadedFile { content, lines, .. } = ctx;
        let BlockMarkers {
            prog_beg,
            prog_end,
            outp_end,
        } = markers;
        let beg_line = prog_beg.span.start.line;
        let end_line = prog_end.span.start.line;
        let out_line = outp_end.span.start.line;
        let raw_line = |l: usize| &content[lines.line_start(l)..lines.line_end(l)];
        let crlf = (beg_line..=end_line).all(|l| raw_line(l).ends_with(b"\r"));
        // (a trailing CR is stripped from every line, whether or not the whole block is CRLF, since bash would
        // otherwise treat it as part of the last word on the line)
        let line = |l: usize| {
            let raw = raw_line(l);
            raw.strip_suffix(b"\r").unwrap_or(raw)
        };

        if out_line == end_line {
            return Err(ParseErrorKind::OutputEndOnProgramEndLine { prog_end, outp_end });
        }

        let start_line = line(beg_line);
        let end_line_text = line(end_line);

        // prefix output lines with the whitespace that the marker lines are indented by
        // https://github.com/nedbat/cog/blob/05842d65800458b1a18eba89770d8cb705cb503a/cogapp/cogapp.py#L57-L58
        let output_prefix = common_ascii_prefix([
            leading_whitespace(start_line),
            leading_whitespace(end_line_text),
        ])
        .unwrap();

        let prog_lines: Vec<&[u8]> = if beg_line == end_line {
            // single-line block: `[[[cogsh echo hi ]]]`
            vec![content[prog_beg.span.end.offset..prog_end.span.start.offset].trim_ascii()]
        } else {
            let middle: Vec<&[u8]> = (beg_line + 1..end_line).map(line).collect();

            // from cog implementation: "If the markers and lines all have the same prefix (end-of-line comment chars,
            // for example), then remove it from all the lines."
            // https://github.com/nedbat/cog/blob/05842d65800458b1a18eba89770d8cb705cb503a/cogapp/cogapp.py#L46-L48
            let marker_lines = [
                &start_line[..prog_beg.span.start.col],
                &end_line_text[..prog_end.span.start.col],
            ];
            let nonblank_middle = middle.iter().copied().filter(|l| !is_blank(l));
            let strip_pfx =
                common_ascii_prefix(marker_lines.into_iter().chain(nonblank_middle)).unwrap();
            let strip = |l: &'a [u8]| l.strip_prefix(strip_pfx).unwrap_or(b"");

            // code on the marker lines themselves (after the start marker / before the end marker)
            let first_rest =
                content[prog_beg.span.end.offset..lines.line_end(beg_line)].trim_ascii();
            let last_pre = strip(&end_line_text[..prog_end.span.start.col]).trim_ascii_end();

            let mut body: Vec<&[u8]> = middle.into_iter().map(strip).collect();
            if !is_blank(last_pre) {
                body.push(last_pre);
            }

            // dedent body lines by their common indentation
            let indents = body
                .iter()
                .filter(|l| !is_blank(l))
                .map(|l| leading_whitespace(l));
            let indent = common_ascii_prefix(indents).unwrap_or(b"");
            let body = body
                .into_iter()
                .map(|l| l.strip_prefix(indent).unwrap_or(l.trim_ascii_start()));

            (!is_blank(first_rest))
                .then_some(first_rest)
                .into_iter()
                .chain(body)
                .collect()
        };

        let mut prog = prog_lines.join(&b'\n');
        prog.push(b'\n');

        let output_prev = lines.line_start(end_line + 1)..lines.line_start(out_line);
        let checksum = Checksum::from_block_suffix(&content[outp_end.span.end.offset..]);
        let end = outp_end.span.end.offset + checksum.map_or(0, |c| c.len);

        Ok(Self {
            markers,
            prog,
            output_prefix,
            output_prev,
            output_prev_lines: end_line + 1..out_line,
            checksum,
            end,
            crlf,
        })
    }

    /// Compute the checksum of the block's previous output and compare it to the saved one. Returns a
    /// [`ParseErrorKind::OutputEdited`] on mismatch, for the caller to treat as an error or a warning.
    pub fn checksum_mismatch(&self, ctx: &LoadedFile) -> Option<ParseErrorKind> {
        let checksum = self.checksum?;
        (!checksum.matches(&ctx.content[self.output_prev.clone()])).then(|| {
            ParseErrorKind::OutputEdited {
                prog_beg: self.markers.prog_beg,
                checksum: self.markers.outp_end.span.end.offset..self.end,
            }
        })
    }
}
