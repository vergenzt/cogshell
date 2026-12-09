mod args;
mod config;
mod error;
mod execute;
mod parse;
mod utils;

use std::fs;
use std::io::{IsTerminal, Write};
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
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<()> {
    if args.output.is_some() && args.files.len() > 1 {
        return Err(Error::msg(
            "--output can only be used with a single input FILE",
        ));
    }
    let num_stdin = args
        .files
        .iter()
        .filter(|f| matches!(f, FileOrStream::Stream(_)))
        .count();
    if num_stdin > 1 {
        return Err(Error::msg("stdin (\"-\") can only be given once"));
    }

    let config = Config::from(&args);
    for source in args.files {
        process_file(source, &config, args.output.as_ref())?;
    }
    Ok(())
}

/// Parse a file, run its blocks, and write the result to `output` (or back to the source)
fn process_file(
    source: FileOrStream<In>,
    config: &Config,
    output: Option<&FileOrStream<Out>>,
) -> Result<()> {
    let source_name = source.to_string();
    let ctx =
        FileContext::new(source, config).map_err(|e| Error::msg(format!("{source_name}: {e}")))?;
    let file =
        File::parse(&ctx).map_err(|e| Error::Report(e.render(std::io::stderr().is_terminal())))?;
    let new_content = execute::run(&file)?;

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
            if new_content != ctx.content {
                write_in_place(path, &new_content).map_err(with_ctx(&ctx.source))?;
            }
        }
    }
    Ok(())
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
