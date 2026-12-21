pub mod io;
pub mod markers;

use std::ffi::OsString;

use io::{FileOrStream, In, Out};
use lexopt::prelude::*;
use markers::MarkerConfig;

pub const HELP: &str = include_str!("help.txt");
pub const USAGE: &str = "Usage: cogshell [OPTIONS] FILE...";
pub const DIFF_CMD_DEFAULT: &str = "git diff --no-index --";

/// What the command line asks us to do
#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // (constructed once)
pub enum Action {
    Run(Args),
    Help,
    Version,
}

#[derive(Debug, Clone)]
pub struct Args {
    pub cfg: RunConfig,

    /// Files to process
    pub files: Vec<FileOrStream<In>>,
    /// Write the output here instead of modifying the input file in place
    pub output: Option<FileOrStream<Out>>,
    /// Whether to actually write results back to the output(s)
    pub write_out: bool,
    /// Return non-zero if any files changed or would change
    pub exit_nonzero_if_changed: bool,
    /// Write the name of each changed file to stdout
    pub list_changed: bool,
    /// Write a diff of each changed file to stdout, using this bash command
    pub diff: Option<OsString>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            cfg: Default::default(),
            files: vec![],
            output: None,
            write_out: true,
            exit_nonzero_if_changed: false,
            list_changed: false,
            diff: None,
        }
    }
}

impl Args {
    /// Where the output for `source` is written: `--output` if given, otherwise back to the source itself (where
    /// stdin's "source" is stdout)
    pub fn output_for(&self, source: &FileOrStream<In>) -> FileOrStream<Out> {
        self.output.clone().unwrap_or_else(|| source.reversed())
    }
}

/// Nested arguments object containing just the flags needed to execute a file
/// (split out for borrowing semantics)
#[derive(Debug, Clone)]
pub struct RunConfig {
    /// Append a checksum after each output end marker
    pub checksums_out: bool,
    /// Raise error if an existing checksum doesn't match its output
    pub checksums_validate_in: bool,
    /// Shell code run once per file (in the same shell) before the first block
    pub prologue: Vec<Vec<u8>>,
    /// Append this to each non-blank line of generated output
    pub suffix: Vec<u8>,
    /// The markers delimiting CogShell blocks
    pub markers: MarkerConfig,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            prologue: vec![],
            suffix: vec![],
            checksums_out: true,
            checksums_validate_in: true,
            markers: MarkerConfig::default(),
        }
    }
}

fn parse(mut parser: lexopt::Parser) -> Result<Action, lexopt::Error> {
    let mut args = Args::default();
    let mut seen_stdin = false;

    while let Some(arg) = parser.next()? {
        match arg {
            Short('h') | Long("help") => return Ok(Action::Help),
            Short('V') | Long("version") => return Ok(Action::Version),
            Value(arg_str) => {
                let arg = arg_str.into();
                if let FileOrStream::Stream(_) = arg {
                    if !seen_stdin {
                        seen_stdin = true;
                    } else {
                        return Err("stdin (\"-\") can only be given once".into());
                    }
                }
                args.files.push(arg);
            }
            Short('o') | Long("output") => {
                args.output = Some(parser.value()?.into());
            }
            Short('p') | Long("prologue") => {
                args.cfg.prologue.push(parser.value()?.into_encoded_bytes());
            }
            Short('s') | Long("suffix") => {
                args.cfg.suffix = parser.value()?.into_encoded_bytes();
            }
            Short('M') | Long("markers") => {
                args.cfg.markers = MarkerConfig::from_bytes(parser.value()?.as_encoded_bytes())?;
            }
            Short('C') | Long("no-checksums") => {
                args.cfg.checksums_out = false;
            }
            Short('f') | Long("force") | Long("no-validate-checksums") => {
                args.cfg.checksums_validate_in = false;
            }
            Short('e') | Long("exit-code") => {
                args.exit_nonzero_if_changed = true;
            }
            Short('W') | Long("no-write") => {
                args.write_out = false;
            }
            Long("check") => {
                args.exit_nonzero_if_changed = true;
                args.write_out = false;
            }
            Short('l') | Long("list-changed") => {
                args.list_changed = true;
            }
            Short('d') | Long("diff") => {
                let cmd = parser.optional_value().filter(|v| !v.is_empty());
                args.diff = Some(cmd.unwrap_or_else(|| DIFF_CMD_DEFAULT.into()));
            }
            _ => return Err(arg.unexpected()),
        }
    }

    validate(&args)?;
    Ok(Action::Run(args))
}

/// Check for invalid combinations of arguments
fn validate(args: &Args) -> Result<(), lexopt::Error> {
    if args.files.is_empty() {
        return Err("at least one FILE is required".into());
    }
    if args.output.is_some() && args.files.len() > 1 {
        return Err("--output can only be used with a single FILE".into());
    }
    if args.list_changed && args.diff.is_some() {
        return Err("--list-changed cannot be used with --diff".into());
    }
    // (otherwise file names or diffs would be mixed in with the output)
    let writes_stdout = args.write_out
        && args
            .files
            .iter()
            .any(|f| matches!(args.output_for(f), FileOrStream::Stream(_)));
    if writes_stdout {
        if args.list_changed {
            return Err("--list-changed cannot be used when writing output to stdout".into());
        }
        if args.diff.is_some() {
            return Err("--diff cannot be used when writing output to stdout".into());
        }
    }
    Ok(())
}

/// Parse the process's command line arguments
pub fn parse_env() -> Result<Action, lexopt::Error> {
    parse(lexopt::Parser::from_env())
}

/// Parse the given arguments (excluding the program name)
#[cfg(test)]
pub fn parse_from<I: Into<std::ffi::OsString>>(
    args: impl IntoIterator<Item = I>,
) -> Result<Action, lexopt::Error> {
    parse(lexopt::Parser::from_args(args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::markers::DEFAULT_MARKERS;

    fn run_args(args: &[&str]) -> Args {
        match parse_from(args).unwrap() {
            Action::Run(args) => args,
            other => panic!("expected Run, got {other:?}"),
        }
    }

    fn err(args: &[&str]) -> String {
        parse_from(args).unwrap_err().to_string()
    }

    #[test]
    fn defaults() {
        let a = run_args(&["file.md"]);
        assert!(a.cfg.prologue.is_empty());
        assert!(a.cfg.checksums_out);
        assert!(a.cfg.checksums_validate_in);
        assert!(a.cfg.suffix.is_empty());
        assert_eq!(a.cfg.markers, MarkerConfig::default());
        assert!(a.write_out);
        assert!(!a.exit_nonzero_if_changed);
        assert!(!a.list_changed);
        assert!(a.diff.is_none());
        assert!(a.output.is_none());
        assert_eq!(a.files.len(), 1);
        assert_eq!(a.files[0].to_string(), "file.md");
    }

    #[test]
    fn all_options() {
        let a = run_args(&[
            "-p",
            "A=1",
            "--prologue=B=2",
            "-C",
            "-f",
            "-s",
            " #",
            "-M",
            "<< >> <end>",
            "-e",
            "-W",
            "-l",
            "a.md",
        ]);
        assert_eq!(a.cfg.prologue, vec![b"A=1".to_vec(), b"B=2".to_vec()]);
        assert!(!a.cfg.checksums_out);
        assert!(!a.cfg.checksums_validate_in);
        assert_eq!(a.cfg.suffix, b" #");
        assert_eq!(a.cfg.markers.to_string(), "<< >> <end>");
        assert!(a.exit_nonzero_if_changed);
        assert!(!a.write_out);
        assert!(a.list_changed);
        assert_eq!(a.files.len(), 1);

        let a = run_args(&[
            "--no-checksums",
            "--no-validate-checksums",
            "--markers=a b c",
            "x",
        ]);
        assert!(!a.cfg.checksums_out);
        assert!(!a.cfg.checksums_validate_in);
        assert_eq!(a.cfg.markers.to_string(), "a b c");
        assert!(!run_args(&["--force", "x"]).cfg.checksums_validate_in);
    }

    #[test]
    fn check_and_diff() {
        let a = run_args(&["--check", "--diff", "a.md", "b.md"]);
        assert!(a.exit_nonzero_if_changed);
        assert!(!a.write_out);
        assert_eq!(a.diff, Some(DIFF_CMD_DEFAULT.into()));

        let a = run_args(&["--check", "--diff=/usr/bin/diff -U3", "a.md", "b.md"]);
        assert_eq!(a.diff, Some("/usr/bin/diff -U3".into()));

        let a = run_args(&["-d", "a.md"]);
        assert!(a.write_out);
        assert_eq!(a.diff, Some(DIFF_CMD_DEFAULT.into()));

        let a = run_args(&["-ddiff -u", "a.md"]);
        assert_eq!(a.diff, Some("diff -u".into()));
    }

    #[test]
    fn multiple_files() {
        let a = run_args(&["a.md", "-", "--", "-weird-name"]);
        let files: Vec<_> = a.files.iter().map(|f| f.to_string()).collect();
        assert_eq!(files, ["a.md", "<stdin>", "-weird-name"]);
    }

    #[test]
    fn help_and_version() {
        assert!(matches!(parse_from(["-h"]), Ok(Action::Help)));
        assert!(matches!(parse_from(["x", "--help"]), Ok(Action::Help)));
        assert!(matches!(parse_from(["-V"]), Ok(Action::Version)));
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
            err(&["-l", "-d", "a"]),
            "--list-changed cannot be used with --diff"
        );
        assert_eq!(err(&["-", "-"]), "stdin (\"-\") can only be given once");
    }

    #[test]
    fn stdout_conflicts() {
        assert_eq!(
            err(&["-l", "-"]),
            "--list-changed cannot be used when writing output to stdout"
        );
        assert_eq!(
            err(&["-d", "-o", "-", "a"]),
            "--diff cannot be used when writing output to stdout"
        );
        // fine when not writing output
        run_args(&["--check", "-l", "-"]);
        run_args(&["-W", "-d", "-o", "-", "a"]);
        // fine when writing to a file
        run_args(&["-l", "-o", "out", "-"]);
    }

    #[test]
    fn help_text_in_sync() {
        assert!(HELP.contains(USAGE));
        assert!(HELP.contains(&format!("(default: '{DEFAULT_MARKERS}')")));
        assert!(HELP.contains(&format!("(default command: '{DIFF_CMD_DEFAULT}')")));
    }
}
