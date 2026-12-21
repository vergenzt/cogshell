use std::borrow::Cow;
use std::ops::Range;

use annotate_snippets::{Annotation, AnnotationKind, Level, Renderer, Snippet};

use crate::args::markers::MarkerConfig;
use crate::parse::{LoadedFile, MarkerInst, MarkerKind};

#[derive(Debug)]
pub enum ParseErrorKind {
    /// Found a marker out of order. `open` holds the markers of the current incomplete block.
    UnexpectedMarker {
        found: MarkerInst,
        open: Vec<MarkerInst>,
    },
    /// Reached end of file in the middle of a block
    UnexpectedEof { open: Vec<MarkerInst> },
    /// Output end marker must be on a later line than the program end marker
    OutputEndOnProgramEndLine {
        prog_end: MarkerInst,
        outp_end: MarkerInst,
    },
    /// The output following a block no longer matches its checksum
    OutputEdited {
        prog_beg: MarkerInst,
        checksum: Range<usize>,
    },
}

#[derive(Debug)]
pub struct ParseError<'a> {
    pub kind: ParseErrorKind,
    pub ctx: &'a LoadedFile,
    /// The markers used to parse the file
    pub markers: &'a MarkerConfig,
}

impl ParseError<'_> {
    fn marker_str(&self, kind: MarkerKind) -> String {
        String::from_utf8_lossy(&self.markers[kind as usize]).into_owned()
    }

    /// Error title, primary span (with label), and context spans (with labels)
    #[allow(clippy::type_complexity)]
    fn describe(&self) -> (String, (Range<usize>, String), Vec<(Range<usize>, String)>) {
        let open_ctx = |open: &[MarkerInst]| -> Vec<_> {
            open.iter()
                .map(|m| (m.span.range(), format!("{} here", m.kind)))
                .collect()
        };
        let expected = |open: &[MarkerInst]| {
            let kind = MarkerKind::from(open.len());
            format!("expected {kind} `{}`", self.marker_str(kind))
        };
        match &self.kind {
            ParseErrorKind::UnexpectedMarker { found, open } => (
                format!(
                    "unexpected {} `{}`; {}",
                    found.kind,
                    self.marker_str(found.kind),
                    expected(open)
                ),
                (found.span.range(), format!("unexpected {}", found.kind)),
                open_ctx(open),
            ),
            ParseErrorKind::UnexpectedEof { open } => {
                let eof = self.ctx.content.len();
                (
                    format!("unexpected end of file; {}", expected(open)),
                    (eof..eof, "end of file".into()),
                    open_ctx(open),
                )
            }
            ParseErrorKind::OutputEndOnProgramEndLine { prog_end, outp_end } => (
                format!(
                    "{} must be on a later line than the {}",
                    outp_end.kind, prog_end.kind
                ),
                (
                    outp_end.span.range(),
                    format!("{} on same line", outp_end.kind),
                ),
                vec![(prog_end.span.range(), format!("{} here", prog_end.kind))],
            ),
            ParseErrorKind::OutputEdited { prog_beg, checksum } => (
                "generated output has been edited since its checksum was written; \
                 delete the checksum to allow regenerating it"
                    .into(),
                (checksum.clone(), "checksum does not match output".into()),
                vec![(prog_beg.span.range(), "block starts here".into())],
            ),
        }
    }

    /// Render a human-readable diagnostic for this error
    pub fn render(&self, styled: bool) -> String {
        self.render_at(Level::ERROR, styled)
    }

    /// Render a human-readable diagnostic for this problem as a (non-fatal) warning
    pub fn render_warning(&self, styled: bool) -> String {
        self.render_at(Level::WARNING, styled)
    }

    fn render_at(&self, level: Level, styled: bool) -> String {
        let (title, (primary, primary_label), context) = self.describe();
        let path = self.ctx.source.display_name().into_owned();

        // annotate-snippets needs a str whose byte offsets match ours; fall back to a one-line message if any span
        // doesn't land on a char boundary (possible if a non-UTF-8 marker matched inside a multi-byte character)
        let source = utf8_preserving_offsets(&self.ctx.content);
        let on_boundary =
            |r: &Range<usize>| source.is_char_boundary(r.start) && source.is_char_boundary(r.end);
        if !(on_boundary(&primary) && context.iter().all(|(r, _)| on_boundary(r))) {
            let loc = self.ctx.lines.loc(primary.start);
            let level_name = if level == Level::WARNING {
                "warning"
            } else {
                "error"
            };
            return format!("{level_name}: {path}:{loc}: {title}");
        }

        let annotations =
            std::iter::once(AnnotationKind::Primary.span(primary).label(primary_label)).chain(
                context
                    .into_iter()
                    .map(|(span, label)| AnnotationKind::Context.span(span).label(label)),
            );
        let annotations: Vec<Annotation> = annotations.collect();
        let report = level
            .primary_title(title)
            .element(Snippet::source(source).path(path).annotations(annotations));
        let renderer = if styled {
            Renderer::styled()
        } else {
            Renderer::plain()
        };
        renderer.render(&[report])
    }
}

/// Decode content as UTF-8, replacing each invalid byte with `?` so that byte offsets are unchanged
fn utf8_preserving_offsets(content: &[u8]) -> Cow<'_, str> {
    if let Ok(s) = std::str::from_utf8(content) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(content.len());
    for chunk in content.utf8_chunks() {
        out.push_str(chunk.valid());
        out.extend(std::iter::repeat_n('?', chunk.invalid().len()));
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_preserve_offsets() {
        let content = b"a\xff\xfe\xc3\xa9\xc3b";
        let s = utf8_preserving_offsets(content);
        assert_eq!(s, "a??\u{e9}?b");
        assert_eq!(s.len(), content.len());
    }
}
