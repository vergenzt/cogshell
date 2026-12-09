use std::ops::Range;

use crate::parse::Loc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: Loc,
    pub end: Loc,
}

impl Span {
    pub fn range(&self) -> Range<usize> {
        self.start.offset..self.end.offset
    }
}

impl From<Span> for Range<usize> {
    fn from(value: Span) -> Range<usize> {
        value.range()
    }
}
