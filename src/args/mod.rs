pub mod io;

use io::{FileOrStream, In, Out};
use lexopt::prelude::*;

use crate::config::MarkerConfig;

pub const HELP: &str = include_str!("help.txt");
pub const USAGE: &str = "Usage: cogshell [OPTIONS] FILE...";

/// What the command line asks us to do
#[derive(Debug)]
pub enum Command {
    Run(Args),
    Help,
    Version,
}

#[derive(Debug, Clone)]
pub struct Args {
    /// Write the output here instead of modifying the input file in place
    pub output: Option<FileOrStream<Out>>,
    /// Shell code run once per file (in the same shell) before the first block
    pub prologue: Vec<Vec<u8>>,
    /// Append a checksum after each output end marker
    pub checksum: bool,
    /// Append this to each non-blank line of generated output
    pub suffix: Vec<u8>,
    /// The markers delimiting CogShell blocks
    pub markers: MarkerConfig,
    /// Don't write anything; just report (via exit code) whether any file would change
    pub check: bool,
    /// With `check`, show a diff of each file that would change
    pub diff: bool,
    /// Files to process
    pub files: Vec<FileOrStream<In>>,
}

/// Parse the process's command line arguments
pub fn parse_env() -> Result<Command, lexopt::Error> {
    parse(lexopt::Parser::from_env())
}

/// Parse the given arguments (excluding the program name)
#[cfg(test)]
pub fn parse_from<I: Into<std::ffi::OsString>>(
    args: impl IntoIterator<Item = I>,
) -> Result<Command, lexopt::Error> {
    parse(lexopt::Parser::from_args(args))
}

fn parse(mut parser: lexopt::Parser) -> Result<Command, lexopt::Error> {
    let mut output = None;
    let mut prologue = Vec::new();
    let mut checksum = false;
    let mut suffix = Vec::new();
    let mut markers = MarkerConfig::default();
    let mut check = false;
    let mut diff = false;
    let mut files = Vec::new();

    while let Some(arg) = parser.next()? {
        match arg {
            Short('o') | Long("output") => output = Some(parser.value()?.into()),
            Short('p') | Long("prologue") => prologue.push(parser.value()?.into_encoded_bytes()),
            Short('c') | Long("checksum") => checksum = true,
            Short('s') | Long("suffix") => suffix = parser.value()?.into_encoded_bytes(),
            Long("markers") => {
                let value = parser.value()?;
                markers = MarkerConfig::from_bytes(value.as_encoded_bytes())
                    .map_err(|e| format!("invalid value {value:?} for '--markers': {e}"))?;
            }
            Long("check") => check = true,
            Long("diff") => diff = true,
            Short('h') | Long("help") => return Ok(Command::Help),
            Short('V') | Long("version") => return Ok(Command::Version),
            Value(file) => files.push(file.into()),
            _ => return Err(arg.unexpected()),
        }
    }

    if files.is_empty() {
        return Err("at least one FILE is required".into());
    }
    if output.is_some() && files.len() > 1 {
        return Err("--output can only be used with a single FILE".into());
    }
    if check && output.is_some() {
        return Err("--check cannot be used with --output".into());
    }
    if diff && !check {
        return Err("--diff can only be used with --check".into());
    }
    let num_stdin = files
        .iter()
        .filter(|f| matches!(f, FileOrStream::Stream(_)))
        .count();
    if num_stdin > 1 {
        return Err("stdin (\"-\") can only be given once".into());
    }

    Ok(Command::Run(Args {
        output,
        prologue,
        checksum,
        suffix,
        markers,
        check,
        diff,
        files,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEFAULT_MARKERS;

    fn run_args(args: &[&str]) -> Args {
        match parse_from(args).unwrap() {
            Command::Run(args) => args,
            other => panic!("expected Run, got {other:?}"),
        }
    }

    fn err(args: &[&str]) -> String {
        parse_from(args).unwrap_err().to_string()
    }

    #[test]
    fn defaults() {
        let a = run_args(&["file.md"]);
        assert!(a.output.is_none());
        assert!(a.prologue.is_empty());
        assert!(!a.checksum);
        assert!(a.suffix.is_empty());
        assert_eq!(a.markers, MarkerConfig::default());
        assert!(!a.check);
        assert!(!a.diff);
        assert_eq!(a.files.len(), 1);
        assert_eq!(a.files[0].to_string(), "file.md");
    }

    #[test]
    fn all_options() {
        let a = run_args(&[
            "-o",
            "out.md",
            "-p",
            "A=1",
            "--prologue=B=2",
            "-c",
            "-s",
            " #",
            "--markers",
            "<< >> <<end>>",
            "a.md",
        ]);
        assert_eq!(a.output.unwrap().to_string(), "out.md");
        assert_eq!(a.prologue, vec![b"A=1".to_vec(), b"B=2".to_vec()]);
        assert!(a.checksum);
        assert_eq!(a.suffix, b" #");
        assert_eq!(a.markers.to_string(), "<< >> <<end>>");
        assert_eq!(a.files.len(), 1);
    }

    #[test]
    fn check_and_diff() {
        let a = run_args(&["--check", "--diff", "a.md", "b.md"]);
        assert!(a.check);
        assert!(a.diff);
    }

    #[test]
    fn multiple_files() {
        let a = run_args(&["a.md", "-", "--", "-weird-name"]);
        let files: Vec<_> = a.files.iter().map(|f| f.to_string()).collect();
        assert_eq!(files, ["a.md", "<stdin>", "-weird-name"]);
    }

    #[test]
    fn help_and_version() {
        assert!(matches!(parse_from(["-h"]), Ok(Command::Help)));
        assert!(matches!(parse_from(["x", "--help"]), Ok(Command::Help)));
        assert!(matches!(parse_from(["-V"]), Ok(Command::Version)));
    }

    #[test]
    fn errors() {
        assert_eq!(err(&[]), "at least one FILE is required");
        assert!(err(&["--bogus", "x"]).contains("--bogus"));
        assert!(err(&["x", "-o"]).contains("missing argument"));
        assert!(err(&["--markers", "a b", "x"]).contains("expected exactly 3"));
        assert_eq!(
            err(&["-o", "out", "a", "b"]),
            "--output can only be used with a single FILE"
        );
        assert_eq!(
            err(&["--check", "-o", "out", "a"]),
            "--check cannot be used with --output"
        );
        assert_eq!(
            err(&["--diff", "a"]),
            "--diff can only be used with --check"
        );
        assert_eq!(err(&["-", "-"]), "stdin (\"-\") can only be given once");
    }

    #[test]
    fn help_text_in_sync() {
        assert!(HELP.contains(USAGE));
        assert!(HELP.contains(&format!("[default: '{DEFAULT_MARKERS}']")));
    }
}
