mod args;
mod config;
mod error;
mod execute;
mod parse;
mod utils;

use std::ffi::OsStr;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use args::io::{FileOrStream, In, Out};
use args::{Args, Command};
use config::Config;
use error::{Error, Result};
use parse::{File, FileContext};

pub fn main() -> ExitCode {
    let args = match args::parse_env() {
        Ok(Command::Run(args)) => args,
        Ok(Command::Help) => {
            print!("{}", args::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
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
    let check = args.check;
    match run(args) {
        Ok(Outcome::Changed) if check => ExitCode::from(CHECK_FAILED),
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Exit code when `--check` finds a file that would change (matching Python's cog)
const CHECK_FAILED: u8 = 5;

/// Result of a successful run
enum Outcome {
    /// No file's content changed
    Unchanged,
    /// At least one file's content changed (or, with `--check`, would change)
    Changed,
}

fn run(args: Args) -> Result<Outcome> {
    let config = Config::from(&args);
    let mut outcome = Outcome::Unchanged;
    for source in args.files {
        let changed = if args.check {
            check_file(source, &config, args.diff)?
        } else {
            process_file(source, &config, args.output.as_ref())?
        };
        if changed {
            outcome = Outcome::Changed;
        }
    }
    Ok(outcome)
}

/// Parse a file and run its blocks, returning its context and new content
fn execute_file(source: FileOrStream<In>, config: &Config) -> Result<(FileContext<'_>, Vec<u8>)> {
    let source_name = source.to_string();
    let ctx =
        FileContext::new(source, config).map_err(|e| Error::msg(format!("{source_name}: {e}")))?;
    let file =
        File::parse(&ctx).map_err(|e| Error::Report(e.render(std::io::stderr().is_terminal())))?;
    let new_content = execute::execute_file_blocks(&file)?.into_owned();
    Ok((ctx, new_content))
}

/// Parse a file and run its blocks without writing anything; report (and optionally diff) the file if it would
/// change. Returns whether it would change.
fn check_file(source: FileOrStream<In>, config: &Config, diff: bool) -> Result<bool> {
    let (ctx, new_content) = execute_file(source, config)?;
    if new_content == ctx.content {
        return Ok(false);
    }
    eprintln!("{}: would change", ctx.source);
    if diff {
        show_diff(&ctx, &new_content)?;
    }
    Ok(true)
}

/// Diff command used by `--diff` when `$COGSHELL_DIFF` is unset or empty
const DEFAULT_DIFF: &str = "git diff --no-index --";

/// Show a diff between a file's current and new content, by running the bash command `$COGSHELL_DIFF OLD NEW`
fn show_diff(ctx: &FileContext, new_content: &[u8]) -> Result<()> {
    let temp_dir = tempfile::Builder::new().prefix("cogshell-").tempdir()?;
    // keep the original file name (and so extension) for the diff tool's benefit
    let (old_path, name) = match &ctx.source {
        // (relative paths get a "./" prefix so names starting with "-" aren't mistaken for options, even by custom
        // diff commands)
        FileOrStream::File(path, _) => (
            Path::new(".").join(path),
            path.file_name().unwrap_or(OsStr::new("new")).to_owned(),
        ),
        FileOrStream::Stream(_) => {
            let old_path = temp_dir.path().join("stdin.old");
            fs::write(&old_path, &ctx.content)?;
            (old_path, "stdin".into())
        }
    };
    let new_path = temp_dir.path().join(name);
    fs::write(&new_path, new_content)?;

    // a bash command (possibly with args), to which the paths are appended
    let diff_cmd = std::env::var_os("COGSHELL_DIFF")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_DIFF.into());
    let label = diff_cmd.to_string_lossy().into_owned();
    let mut script = diff_cmd;
    script.push(r#" "$@""#);
    let status = std::process::Command::new("bash")
        .arg("-c")
        .arg(script)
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

/// Parse a file, run its blocks, and write the result to `output` (or back to the source). Returns whether the
/// content changed.
fn process_file(
    source: FileOrStream<In>,
    config: &Config,
    output: Option<&FileOrStream<Out>>,
) -> Result<bool> {
    let (ctx, new_content) = execute_file(source, config)?;
    let changed = new_content != ctx.content;

    match (output, &ctx.source) {
        (Some(out), _) => {
            let mut w = out.open().map_err(with_ctx(out))?;
            w.write_all(&new_content)
                .and_then(|_| w.flush())
                .map_err(with_ctx(out))?;
        }
        (None, FileOrStream::Stream(_)) => {
            let mut w = std::io::stdout().lock();
            w.write_all(&new_content)
                .and_then(|_| w.flush())
                .map_err(with_ctx(&ctx.source))?;
        }
        (None, FileOrStream::File(path, _)) => {
            if changed {
                write_in_place(path, &new_content).map_err(with_ctx(&ctx.source))?;
            }
        }
    }
    Ok(changed)
}

/// Annotate an I/O error with the file it relates to
fn with_ctx(dest: &dyn std::fmt::Display) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |e| Error::msg(format!("{dest}: {e}"))
}

/// Atomically replace the file at `path` with `content`, preserving its permissions
fn write_in_place(path: &std::path::Path, content: &[u8]) -> std::io::Result<()> {
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => std::path::Path::new("."),
    };
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(content)?;
    tmp.as_file().sync_all()?;
    fs::set_permissions(tmp.path(), fs::metadata(path)?.permissions())?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
