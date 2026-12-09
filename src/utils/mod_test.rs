use super::*;
use yare::parameterized;

#[parameterized(
  no_lines = { &[], None },
  single_line = { &[b"hello world"], Some(b"hello world") },
  no_common = { &[b"abc", b"xyz"], Some(b"") },
  one_is_prefix_of_other = { &[b"foo", b"foobar"], Some(b"foo") },
  other_is_prefix_of_one = { &[b"foobar", b"foo"], Some(b"foo") },
  all_identical = { &[b"hello", b"hello", b"hello"], Some(b"hello") },
  with_empty_string = { &[b"foo", b"", b"bar"], Some(b"") },
  utf8_multibyte = { &["café latte".as_bytes(), "cafå mocha".as_bytes()], Some(b"caf") },
  utf8_shared_char_is_not_ascii = { &["# é a".as_bytes(), "# é b".as_bytes()], Some(b"# ") },
  single_line_non_ascii = { &["ab€cd".as_bytes()], Some(b"ab") },
  latin1_lead_byte = { &[b"\xc3[[[cogsh", b"\xc3echo hi"], Some(b"") },
  invalid_then_split_utf8 = { &[b"#\xff\xc3\xa9", b"#\xff\xc3\xa8"], Some(b"#") },
  whitespace_increasing = { &[b"  asdf", b"    jkl", b"      foo"], Some(b"  ") },
  whitespace_mixed = { &[b"   \tasdf", b"\t jkl"], Some(b"") },
)]
fn test_common_prefix(inputs: &[&[u8]], expected: Option<&[u8]>) {
    assert_eq!(common_ascii_prefix(inputs), expected);
}

#[parameterized(
  empty = { b"", b"" },
  none = { b"abc", b"" },
  spaces = { b"    hello world", b"    " },
  mixed = { b" \t x", b" \t " },
  all = { b"   ", b"   " },
)]
fn test_leading_whitespace(input: &[u8], expected: &[u8]) {
    assert_eq!(leading_whitespace(input), expected);
}
