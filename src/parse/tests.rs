use std::marker::PhantomData;
use std::path::PathBuf;

use yare::parameterized;

use super::*;
use crate::args::RunConfig;
use crate::args::io::FileOrStream;

fn config() -> RunConfig {
    RunConfig::default()
}

fn ctx(content: &str) -> LoadedFile {
    LoadedFile::from_content(
        FileOrStream::File(PathBuf::from("test.txt"), PhantomData),
        content.as_bytes().to_vec(),
    )
}

fn parse_one(content: &str) -> (String, String, String) {
    let config = config();
    let ctx = ctx(content);
    let file = ParsedFile::parse(&ctx, &config)
        .map_err(|e| e.render(false))
        .unwrap();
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
    let ctx = ctx(content);
    ParsedFile::parse(&ctx, &config).unwrap_err().render(false)
}

fn crlf(content: &str) -> bool {
    let config = config();
    let ctx = ctx(content);
    ParsedFile::parse(&ctx, &config).unwrap().blocks[0].crlf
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
    let ctx = ctx("a\nb [[[cogsh\n]]]\n[[[end]]]\n");
    let file = ParsedFile::parse(&ctx, &config).unwrap();
    let start = file.blocks[0].markers.prog_beg.span.start;
    assert_eq!((start.line, start.col, start.offset), (1, 2, 4));
    assert_eq!(start.to_string(), "2:3");
}

#[test]
fn no_blocks() {
    let config = config();
    let ctx = ctx("nothing to see here\n");
    assert!(ParsedFile::parse(&ctx, &config).unwrap().blocks.is_empty());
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
    let edited = good.replace("out\n", "edited\n");
    let err = parse_err(&edited);
    assert!(err.contains("generated output has been edited"), "{err}");

    // with validation disabled, it's a warning instead
    let config = RunConfig {
        checksums_validate_in: false,
        ..config()
    };
    let ctx = ctx(&edited);
    let file = ParsedFile::parse(&ctx, &config).unwrap();
    assert_eq!(file.blocks.len(), 1);
    assert_eq!(file.warnings.len(), 1);
    let warning = file.warnings[0].render_warning(false);
    assert!(
        warning.starts_with("warning: generated output has been edited"),
        "{warning}"
    );
}

#[test]
fn prev_output_lines() {
    let config = config();
    let ctx = ctx("a\n[[[cogsh\n]]]\nx\ny\n[[[end]]]\n[[[cogsh ]]]\n[[[end]]]\n");
    let file = ParsedFile::parse(&ctx, &config).unwrap();
    assert_eq!(file.blocks[0].output_prev_lines, 3..5);
    assert_eq!(file.blocks[1].output_prev_lines, 7..7);
}
