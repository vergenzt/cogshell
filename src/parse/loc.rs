use std::fmt::{self, Display};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Loc {
    /// Byte offset
    pub offset: usize,
    /// Line number (0-indexed)
    pub line: usize,
    /// Column number, in bytes (0-indexed)
    pub col: usize,
}

impl Display for Loc {
    /// Formats as 1-indexed `line:col`, as conventional for editors and compilers
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line + 1, self.col + 1)
    }
}

/// Index of line start offsets, for converting byte offsets into line/column locations
#[derive(Debug, Clone)]
pub struct LinesIndex {
    /// Offset of the start of each line
    starts: Vec<usize>,
    /// Total length of the content
    len: usize,
}

impl LinesIndex {
    pub fn new(content: &[u8]) -> Self {
        let starts = std::iter::once(0)
            .chain(
                content
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| **c == b'\n')
                    .map(|(i, _)| i + 1),
            )
            .collect();
        Self {
            starts,
            len: content.len(),
        }
    }

    pub fn loc(&self, offset: usize) -> Loc {
        let line = self.starts.partition_point(|&s| s <= offset) - 1;
        Loc {
            offset,
            line,
            col: offset - self.starts[line],
        }
    }

    /// Offset of the start of the given line (or end of content, if past the last line)
    pub fn line_start(&self, line: usize) -> usize {
        self.starts.get(line).copied().unwrap_or(self.len)
    }

    /// Offset of the end of the given line, excluding its newline
    pub fn line_end(&self, line: usize) -> usize {
        match self.starts.get(line + 1) {
            Some(next) => next - 1,
            None => self.len,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locs() {
        let idx = LinesIndex::new(b"ab\ncd\n\nx");
        assert_eq!(
            idx.loc(0),
            Loc {
                offset: 0,
                line: 0,
                col: 0
            }
        );
        assert_eq!(
            idx.loc(2),
            Loc {
                offset: 2,
                line: 0,
                col: 2
            }
        );
        assert_eq!(
            idx.loc(3),
            Loc {
                offset: 3,
                line: 1,
                col: 0
            }
        );
        assert_eq!(
            idx.loc(6),
            Loc {
                offset: 6,
                line: 2,
                col: 0
            }
        );
        assert_eq!(
            idx.loc(7),
            Loc {
                offset: 7,
                line: 3,
                col: 0
            }
        );
        assert_eq!(
            idx.loc(8),
            Loc {
                offset: 8,
                line: 3,
                col: 1
            }
        );
        assert_eq!(idx.line_end(0), 2);
        assert_eq!(idx.line_end(2), 6);
        assert_eq!(idx.line_end(3), 8);
        assert_eq!(idx.line_start(4), 8);
    }
}
