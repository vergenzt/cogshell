use std::fmt::{self, Display};

use crate::parse::Span;

/// An instance of a marker found in the source content
#[derive(Debug, Clone, Copy)]
pub struct MarkerInst {
    pub kind: MarkerKind,
    /// The span within the content where the marker was found
    pub span: Span,
}

/// A kind of marker
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    // (note: order matters; discriminant used as index into parser state vec and marker config.)
    /// Indicates the start of an embedded CogShell program
    ProgramStart = 0,
    /// Indicates the end of an embedded CogShell program, and the start of its output
    ProgramEnd = 1,
    /// Indicates the end of an embedded CogShell program's output
    OutputEnd = 2,
}

impl MarkerKind {
    pub const ALL: [MarkerKind; 3] = [Self::ProgramStart, Self::ProgramEnd, Self::OutputEnd];

    pub fn description(self) -> &'static str {
        match self {
            MarkerKind::ProgramStart => "program start marker",
            MarkerKind::ProgramEnd => "program end marker",
            MarkerKind::OutputEnd => "output end marker",
        }
    }
}

impl From<usize> for MarkerKind {
    fn from(i: usize) -> MarkerKind {
        Self::ALL[i]
    }
}

impl Display for MarkerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}
