use std::borrow::Borrow;

#[cfg(test)]
mod mod_test;

/// Longest common prefix of the given lines, consisting only of ASCII bytes. (Restricting to ASCII means the prefix
/// can never end partway through a multi-byte character, whatever the file's encoding.)
///
/// Returns `None` if there are no lines; for a single line, returns its leading ASCII bytes.
pub fn common_ascii_prefix<'a, Iter, Item>(lines: Iter) -> Option<&'a [u8]>
where
    Item: Borrow<&'a [u8]>,
    Iter: IntoIterator<Item = Item>,
{
    let mut lines = lines.into_iter();
    let first: &'a [u8] = lines.next()?.borrow();
    let mut comm_pfx = &first[..first.iter().take_while(|c| c.is_ascii()).count()];
    for line in lines {
        let in_common = comm_pfx
            .iter()
            .zip(line.borrow().iter())
            .take_while(|(c1, c2)| c1 == c2)
            .count();
        comm_pfx = &comm_pfx[..in_common];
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
