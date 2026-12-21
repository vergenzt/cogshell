use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use uuid::Uuid;

use crate::args::RunConfig;
use crate::args::io::FileOrStream;
use crate::error::{Error, Result};
use crate::parse::{Block, Checksum, ParsedFile};

const DRIVER: &str = include_str!("driver.sh");

/// Run all blocks in the file (in a single shell process) and return the file's new content (borrowed from the
/// original if there are no blocks)
pub fn execute_file_blocks<'f>(file: &'f ParsedFile, cfg: &RunConfig) -> Result<Cow<'f, [u8]>> {
    if file.blocks.is_empty() {
        return Ok(Cow::Borrowed(&file.content));
    }

    let temp_dir = tempfile::Builder::new().prefix("cogshell-").tempdir()?;
    let temp_path = temp_dir.path();
    let write_temp = |name: &OsStr, content: &[u8]| -> io::Result<std::path::PathBuf> {
        let path = temp_path.join(name);
        fs::write(&path, content)?;
        Ok(path)
    };

    // file extension of source (raw, without leading dot), so that previous-output files can be handled per type
    let source_ext = match &file.source {
        FileOrStream::File(path, _) => path.extension(),
        FileOrStream::Stream(_) => None,
    };

    // nonces to figure out where the prologue and each block's output end
    let new_terminator = || format!("COGSH-END-{}", Uuid::new_v4().simple());
    let prologue_terminator = new_terminator();
    let terminators: Vec<String> = file.blocks.iter().map(|_| new_terminator()).collect();

    let mut cmd = Command::new("bash");
    cmd.arg("-c").arg(DRIVER);
    cmd.arg(OsStr::from_bytes(file.source.name_bytes())); // make source also available as $0
    cmd.arg(&prologue_terminator);
    cmd.args(&terminators); // passed as args rather than env to reduce visibility to block code

    cmd.env("COGSH_FILE", OsStr::from_bytes(file.source.name_bytes()));
    cmd.env("COGSH_TEMP_DIR", temp_path);
    cmd.env("COGSH_NUM_BLOCKS", file.blocks.len().to_string());
    if !cfg.prologue.is_empty() {
        let mut prologue = cfg.prologue.join(&b'\n');
        prologue.push(b'\n');
        cmd.env(
            "COGSH_PROLOGUE",
            write_temp(OsStr::new("prologue.sh"), &prologue)?,
        );
    }

    for (i0, block) in file.blocks.iter().enumerate() {
        let i = i0 + 1; // 1-based indexing for var names
        let start = block.markers.prog_beg.span.start;
        // (line numbers are 1-based; for empty previous output, END is START - 1)
        let var = |name: &str| format!("COGSH_{name}_{i}");
        cmd.env(var("PROG_START"), (start.line + 1).to_string());
        let prev_lines = &block.output_prev_lines;
        cmd.env(var("PREV_OUTPUT_START"), (prev_lines.start + 1).to_string());
        cmd.env(var("PREV_OUTPUT_END"), prev_lines.end.to_string());
        let prog_fname = OsString::from(format!("block_{i}.sh"));
        cmd.env(var("PROG_FILE"), write_temp(&prog_fname, &block.prog)?);
        let prev = dedent(
            &file.content[block.output_prev.clone()],
            block.output_prefix,
        );
        let mut prev_name = OsString::from(format!("output_prev_{i}"));
        if let Some(ext) = source_ext {
            prev_name.push(".");
            prev_name.push(ext);
        }
        cmd.env(var("PREV_OUTPUT"), write_temp(&prev_name, &prev)?);
    }

    // run in the directory containing the source file (if source is not stdin)
    if let FileOrStream::File(path, _) = &file.source {
        let parent = std::path::absolute(path)?.parent().map(Path::to_path_buf);
        if let Some(parent) = parent {
            cmd.current_dir(parent);
        }
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = cmd
        .spawn()
        .map_err(|e| Error::msg(format!("failed to run bash: {e}")))?;
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    // (the prologue's stdout is redirected to stderr, so there's no output to keep here)
    if read_until_terminator(&mut reader, prologue_terminator.as_bytes())?.is_none() {
        drop(reader);
        let status = child.wait()?;
        return Err(Error::msg(format!(
            "{}: prologue {}",
            file.source,
            failure_reason(status)
        )));
    }

    let mut outputs = Vec::with_capacity(file.blocks.len());
    for (block, terminator) in file.blocks.iter().zip(&terminators) {
        match read_until_terminator(&mut reader, terminator.as_bytes())? {
            Some(output) => outputs.push(output),
            None => {
                drop(reader);
                let status = child.wait()?;
                let loc = block.markers.prog_beg.span.start;
                return Err(Error::msg(format!(
                    "{}:{loc}: block {}",
                    file.source,
                    failure_reason(status)
                )));
            }
        }
    }
    drop(reader);
    let status = child.wait()?;
    if !status.success() {
        return Err(Error::msg(format!(
            "{}: cogshell driver failed ({status})",
            file.source
        )));
    }
    Ok(Cow::Owned(render(file, cfg, &outputs)))
}

/// Remove `prefix` from the start of each line of `text` which starts with it (undoing the output prefix added by
/// [`format_output`])
fn dedent<'t>(text: &'t [u8], prefix: &[u8]) -> Cow<'t, [u8]> {
    if prefix.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut out = Vec::with_capacity(text.len());
    for line in text.split_inclusive(|&b| b == b'\n') {
        out.extend_from_slice(line.strip_prefix(prefix).unwrap_or(line));
    }
    Cow::Owned(out)
}

/// Describe why the driver stopped before reaching a terminator
fn failure_reason(status: ExitStatus) -> String {
    if status.success() {
        "exited early".to_string()
    } else {
        format!("failed ({status})")
    }
}

/// Read lines until one consisting of exactly `terminator`. Returns `None` on EOF.
///
/// The driver prints "\n<terminator>\n" after each block, so the extra newline it adds is removed from the result.
fn read_until_terminator(
    reader: &mut impl BufRead,
    terminator: &[u8],
) -> io::Result<Option<Vec<u8>>> {
    let mut output = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        if line.strip_suffix(b"\n") == Some(terminator) {
            let extra_newline = output.pop();
            debug_assert_eq!(extra_newline, Some(b'\n'));
            return Ok(Some(output));
        }
        output.extend_from_slice(&line);
    }
}

/// Format a block's raw output for insertion into the file: prefix and suffix non-blank lines, and ensure the output
/// ends with a newline (so the output end marker stays on its own line). With `crlf`, every line ends with CRLF
/// (whether or not the raw output's lines already did).
fn format_output(raw: &[u8], prefix: &[u8], suffix: &[u8], crlf: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    if raw.is_empty() {
        return out;
    }
    let raw = raw.strip_suffix(b"\n").unwrap_or(raw);
    for line in raw.split(|&b| b == b'\n') {
        let line = if crlf {
            line.strip_suffix(b"\r").unwrap_or(line)
        } else {
            line
        };
        if !line.is_empty() {
            out.extend_from_slice(prefix);
            out.extend_from_slice(line);
            out.extend_from_slice(suffix);
        }
        out.extend_from_slice(if crlf { b"\r\n" } else { b"\n" });
    }
    out
}

/// Splice the new block outputs into the file content
fn render(file: &ParsedFile, cfg: &RunConfig, outputs: &[Vec<u8>]) -> Vec<u8> {
    let content = &file.content;
    let mut out = Vec::with_capacity(content.len());
    let mut cursor = 0;
    for (block, raw) in file.blocks.iter().zip(outputs) {
        let Block {
            output_prev,
            markers,
            end,
            ..
        } = block;
        let generated = format_output(raw, block.output_prefix, &cfg.suffix, block.crlf);

        // everything up to and including the program end marker's line
        out.extend_from_slice(&content[cursor..output_prev.start]);
        out.extend_from_slice(&generated);
        // the output end marker's line, up to and including the marker
        out.extend_from_slice(&content[output_prev.end..markers.outp_end.span.end.offset]);
        if cfg.checksums_out {
            out.extend_from_slice(Checksum::format(&generated).as_bytes());
        }
        // (any previous checksum is skipped, and dropped if checksums are not enabled)
        cursor = *end;
    }
    out.extend_from_slice(&content[cursor..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminator_parsing() {
        let mut r = &b"a\nb\n\nT1\nc\nT2\n\nT3\n"[..];
        assert_eq!(
            read_until_terminator(&mut r, b"T1").unwrap().unwrap(),
            b"a\nb\n"
        );
        assert_eq!(read_until_terminator(&mut r, b"T2").unwrap().unwrap(), b"c");
        assert_eq!(read_until_terminator(&mut r, b"T3").unwrap().unwrap(), b"");
        assert_eq!(read_until_terminator(&mut r, b"T4").unwrap(), None);
    }

    #[test]
    fn dedenting() {
        assert_eq!(dedent(b"  a\n", b""), &b"  a\n"[..]);
        assert_eq!(dedent(b"  a\n\n b\n  c", b"  "), &b"a\n\n b\nc"[..]);
    }

    #[test]
    fn output_formatting() {
        assert_eq!(format_output(b"", b"  ", b"", false), b"");
        assert_eq!(format_output(b"a", b"  ", b"", false), b"  a\n");
        assert_eq!(
            format_output(b"a\n\nb\n", b"  ", b" #", false),
            b"  a #\n\n  b #\n"
        );
        // CRLF: every line gets CRLF, without doubling CRs already in the output
        assert_eq!(format_output(b"", b"  ", b"", true), b"");
        assert_eq!(
            format_output(b"a\n\nb\r\n", b"  ", b" #", true),
            b"  a #\r\n\r\n  b #\r\n"
        );
    }
}
