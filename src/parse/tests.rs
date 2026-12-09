use std::path::PathBuf;

use yare::parameterized;

use super::*;
use crate::args::io::{FileOrStream, In};
use crate::config::{Config, MarkerConfig};

fn config() -> Config {
    Config {
        output_checksums: false,
        output_line_suffix: vec![],
        prologue: vec![],
        markers: MarkerConfig::default(),
    }
}

fn ctx<'a>(config: &'a Config, content: &str) -> FileContext<'a> {
    FileContext::from_content(
        FileOrStream::File(PathBuf::from("test.txt"), In),
        content.as_bytes().to_vec(),
        config,
    )
}

fn parse_one(content: &str) -> (String, String, String) {
    let config = config();
    let ctx = ctx(&config, content);
    let file = File::parse(&ctx).map_err(|e| e.render(false)).unwrap();
    assert_eq!(file.blocks.len(), 1);
    let b = &file.blocks[0];
    let s = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
    (
        s(&b.prog),
        s(b.output_prefix),
        s(&ctx.content[b.output_prev.clone()]),
    )
}

#[parameterized(
  single_line = {
    "<!--[[[cogsh echo hi ]]]-->\nold\n<!--[[[end]]]-->\n",
    "echo hi\n", "", "old\n",
  },
  multi_line_html_comment = {
    "<!--[[[cogsh\necho hi\n]]]-->\n<!--[[[end]]]-->\n",
    "echo hi\n", "", "",
  },
  comment_prefix_stripped = {
    "# [[[cogsh\n# echo a\n#   echo b\n# ]]]\nx\ny\n# [[[end]]]\n",
    "echo a\n  echo b\n", "", "x\ny\n",
  },
  indented_and_dedented = {
    "  // [[[cogsh\n  //     if true; then\n  //       echo a\n  //     fi\n  // ]]]\n  // [[[end]]]\n",
    "if true; then\n  echo a\nfi\n", "  ", "",
  },
  code_on_marker_lines = {
    "[[[cogsh echo a\n  echo b\n  echo c ]]]\n[[[end]]]",
    "echo a\necho b\necho c\n", "", "",
  },
  blank_lines_kept = {
    "# [[[cogsh\n# echo a\n\n# echo b\n# ]]]\n# [[[end]]]\n",
    "echo a\n\necho b\n", "", "",
  },
  crlf_stripped = {
    "  # [[[cogsh\r\n  # if true; then\r\n  #   echo a\r\n\r\n  # fi\r\n  # ]]]\r\nold\r\n  # [[[end]]]\r\n",
    "if true; then\n  echo a\n\nfi\n", "  ", "old\r\n",
  },
)]
fn block_parsing(content: &str, prog: &str, prefix: &str, prev: &str) {
    assert_eq!(
        parse_one(content),
        (prog.into(), prefix.into(), prev.into())
    );
}

fn parse_err(content: &str) -> String {
    let config = config();
    let ctx = ctx(&config, content);
    File::parse(&ctx).unwrap_err().render(false)
}

fn crlf(content: &str) -> bool {
    let config = config();
    let ctx = ctx(&config, content);
    File::parse(&ctx).unwrap().blocks[0].crlf
}

#[test]
fn crlf_detection() {
    assert!(crlf("[[[cogsh echo ]]]\r\n[[[end]]]\n"));
    assert!(crlf("[[[cogsh\r\necho\r\n]]]\r\n[[[end]]]\n"));
    assert!(!crlf("[[[cogsh echo ]]]\n[[[end]]]\r\n"));
    // mixed line endings within the program: not CRLF
    assert!(!crlf("[[[cogsh\r\necho\n]]]\r\n[[[end]]]\r\n"));
}

#[test]
fn locations() {
    let config = config();
    let ctx = ctx(&config, "a\nb [[[cogsh\n]]]\n[[[end]]]\n");
    let file = File::parse(&ctx).unwrap();
    let start = file.blocks[0].markers.prog_beg.span.start;
    assert_eq!((start.line, start.col, start.offset), (1, 2, 4));
    assert_eq!(start.to_string(), "2:3");
}

#[test]
fn no_blocks() {
    let config = config();
    let ctx = ctx(&config, "nothing to see here\n");
    assert!(File::parse(&ctx).unwrap().blocks.is_empty());
}

#[test]
fn unexpected_marker() {
    let err = parse_err("[[[cogsh\n[[[end]]]\n");
    assert!(
        err.contains("unexpected output end marker `[[[end]]]`; expected program end marker `]]]`"),
        "{err}"
    );
    assert!(err.contains("test.txt:2:1"), "{err}");
}

#[test]
fn unexpected_eof() {
    let err = parse_err("[[[cogsh echo ]]]\nfoo\n");
    assert!(
        err.contains("unexpected end of file; expected output end marker `[[[end]]]`"),
        "{err}"
    );
}

#[test]
fn end_markers_same_line() {
    let err = parse_err("[[[cogsh echo ]]] [[[end]]]\n");
    assert!(err.contains("must be on a later line"), "{err}");
}

#[test]
fn edited_output() {
    let good = format!(
        "[[[cogsh echo ]]]\nout\n[[[end]]]{}\n",
        Checksum::format(b"out\n")
    );
    parse_one(&good);
    let err = parse_err(&good.replace("out\n", "edited\n"));
    assert!(err.contains("generated output has been edited"), "{err}");
}
