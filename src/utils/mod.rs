use std::borrow::Borrow;

#[cfg(test)]
mod mod_test;

/// Longest common prefix of the given lines. If the byte-wise common prefix ends in the middle of a UTF-8 character,
/// it is shortened to end on a character boundary.
///
/// Returns `None` if there are no lines; a single line is its own common prefix.
pub fn common_prefix_of_chars<'a, Iter, Item>(lines: Iter) -> Option<&'a [u8]>
where
    Item: Borrow<&'a [u8]>,
    Iter: IntoIterator<Item = Item>,
{
    let mut lines = lines.into_iter();
    let mut comm_pfx: &'a [u8] = lines.next()?.borrow();
    for line in lines {
        let in_common = comm_pfx
            .iter()
            .zip(line.borrow().iter())
            .take_while(|(c1, c2)| c1 == c2)
            .count();
        comm_pfx = &comm_pfx[..in_common];
    }
    // don't split a multi-byte UTF-8 character (but tolerate non-UTF-8 content elsewhere)
    if let Err(e) = std::str::from_utf8(comm_pfx)
        && e.error_len().is_none()
    {
        comm_pfx = &comm_pfx[..e.valid_up_to()];
    }
    Some(comm_pfx)
}

/// Get any leading (ascii) whitespace at the beginning of the given line
pub fn leading_whitespace(s: &[u8]) -> &[u8] {
    let n = s.iter().take_while(|c| c.is_ascii_whitespace()).count();
    &s[..n]
}

/// Whether the line consists entirely of (ascii) whitespace
pub fn is_blank(s: &[u8]) -> bool {
    s.iter().all(u8::is_ascii_whitespace)
}
