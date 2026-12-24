mod args;
mod error;
mod execute;
mod parse;
mod utils;

use std::ffi::{OsStr, OsString};
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;
use std::{fs, ops};

use args::io::{FileOrStream, In};
use args::{Action, Args, RunConfig};
use error::{Error, Result};
use parse::{LoadedFile, ParsedFile};

pub fn main() -> ExitCode {
    let args = match args::parse_env() {
        Ok(Action::Run(args)) => args,
        Ok(Action::Help) => {
            print!("{}", args::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Action::Version) => {
            println!("cogshell {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!(
                "error: {e}\n\n{}\n\nFor more information, try '--help'.",
                args::USAGE
            );
            return ExitCode::from(2);
        }
    };
    match run(&args) {
        Ok(Outcome::Changed) if args.exit_nonzero_if_changed => ExitCode::from(EXIT_CODE_CHANGED),
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Exit code when `--exit-code` is given and a file changes (matching Python's cog's `--check`)
const EXIT_CODE_CHANGED: u8 = 5;

/// Result of processing one or more files
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// No file's content changed
    Unchanged,
    /// At least one file's content changed (or, with `--no-write`, would change)
    Changed,
}

impl ops::BitOrAssign for Outcome {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = if *self == Outcome::Unchanged && rhs == Outcome::Unchanged {
            Outcome::Unchanged
        } else {
            Outcome::Changed
        };
    }
}

fn run(args: &Args) -> Result<Outcome> {
    let mut outcome = Outcome::Unchanged;
    for source in args.io.inputs() {
        outcome |= process_file(source, args)?;
    }
    Ok(outcome)
}

/// Parse a file, run its blocks, report on whether it changed (as requested by `args`), and write the result (unless
/// `--no-write` was given)
fn process_file(source: &FileOrStream<In>, args: &Args) -> Result<Outcome> {
    let loaded = LoadedFile::load_from(source.clone()).map_err(with_ctx(source))?;
    let new_content = execute_file(&loaded, &args.cfg)?;
    let changed = new_content != loaded.content;

    if changed {
        if args.list_changed {
            let mut stdout = io::stdout().lock();
            stdout.write_all(source.name().as_encoded_bytes())?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
        if let Some(diff_cmd) = &args.diff {
            show_diff(&loaded, &new_content, diff_cmd)?;
        }
    }

    if let Some(output) = args.io.output_for(source) {
        // a file being modified in place is left untouched if it hasn't changed (preserving its mtime)
        let unchanged_in_place = args.io.is_in_place() && output.is_file() && !changed;
        if !unchanged_in_place {
            output.write_all(&new_content).map_err(with_ctx(&output))?;
        }
    }

    Ok(if changed {
        Outcome::Changed
    } else {
        Outcome::Unchanged
    })
}

/// Parse a loaded file (reporting any warnings) and run its blocks, returning its new content
fn execute_file(loaded: &LoadedFile, cfg: &RunConfig) -> Result<Vec<u8>> {
    let styled = io::stderr().is_terminal();
    let file = ParsedFile::parse(loaded, cfg).map_err(|e| Error::Report(e.render(styled)))?;
    for warning in &file.warnings {
        eprintln!("{}", warning.render_warning(styled));
    }
    Ok(execute::execute_file_blocks(&file, cfg)?.into_owned())
}

/// Show a diff between a file's current and new content, by running the bash command `DIFF_CMD OLD NEW`
fn show_diff(ctx: &LoadedFile, new_content: &[u8], diff_cmd: &OsString) -> Result<()> {
    let temp_dir = tempfile::Builder::new().prefix("cogshell-").tempdir()?;
    // (separate directories, so that stdin's old and new files don't share a path)
    let (old_dir, new_dir) = (temp_dir.path().join("old"), temp_dir.path().join("new"));
    fs::create_dir_all(&old_dir)?;
    fs::create_dir_all(&new_dir)?;
    let old_path = ctx.source.as_file(&ctx.content, &old_dir)?;
    // keep the original file name (and so extension) for the diff tool's benefit
    let name = Path::new(ctx.source.name()).file_name();
    let new_path = new_dir.join(name.unwrap_or(OsStr::new("new")));
    fs::write(&new_path, new_content)?;

    // a bash command (possibly with args), to which the paths are appended
    let label = diff_cmd.to_string_lossy().into_owned();
    let mut script = diff_cmd.clone();
    script.push(r#" "$@""#);
    let status = std::process::Command::new("bash")
        .arg("-c")
        .arg(&script)
        .arg("cogshell-diff")
        .arg(&old_path)
        .arg(&new_path)
        .status()
        .map_err(|e| Error::msg(format!("failed to run diff command {label:?}: {e}")))?;
    // like diff(1), exit code 1 means "files differ"
    match status.code() {
        Some(0 | 1) => Ok(()),
        _ => Err(Error::msg(format!(
            "diff command {label:?} failed ({status})"
        ))),
    }
}

/// Annotate an I/O error with the file it relates to
fn with_ctx(dest: &dyn std::fmt::Display) -> impl FnOnce(io::Error) -> Error + '_ {
    move |e| Error::msg(format!("{dest}: {e}"))
}
