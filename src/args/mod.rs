mod config_file;
mod io_args;
mod io_config;
pub mod io_types;
pub mod markers;
mod process;

use io_types::{FileOrStream, In, Out};
use lexopt::prelude::*;
use markers::MarkerConfig;

pub use io_args::IOArgs;
pub use io_config::{IOConfig, IOConfigLayer};
pub use process::ProcessArgs;

use anyhow::{Error, Result, bail};

use crate::args::config_file::contents::ConfigFileContents;

use self::config_file::{arg::ConfigFileArg, file::ConfigFile};
use self::io_args::IOArgConfigured;

pub const HELP: &str = include_str!("help.txt");
pub const USAGE: &str = "Usage: cogshell [OPTIONS] FILE...";
pub const DIFF_CMD_DEFAULT: &str = "git diff --no-index --";

/// What the command line asks us to do
#[derive(Debug)]
pub enum CliAction {
    Run(CliArgs),
    Help,
    Version,
}

/// What the command line asks us to do
#[derive(Debug, Clone, Default)]
pub struct CliArgs {
    /// Options for the run as a whole (not settable per file, nor in config files)
    pub process: ProcessArgs,
    /// What to process, and where the results go
    pub io: IOArgs,
    /// Options given on the command line, which take precedence over config files
    pub io_config: IOConfigLayer,
}

impl CliArgs {
    pub fn io_args_configured(&self) -> Result<Vec<IOArgConfigured>> {
      let config_file = self.process.config_file.resolve().map_err(Error::new)?;
        if let IOArgs::To(input, output) = self.io {
          let

        }

        let inputs = match self.io {
            IOArgs::InPlace(inputs) | IOArgs::NoWrite(inputs) => {
                if inputs.is_empty() {
                    config.named_paths()
                } else {
                    inputs
                }
            }
            IOArgs::To(input, _) => vec![input],
        };

        let inputs = match self.io.inputs() {
            [] => config.named_paths(),
            cli_inputs => cli_inputs.to_vec(),
        };
        if inputs.is_empty() {
            bail!("at least one FILE is required");
        }

        let cli_config = self.io_config;

        inputs
            .into_iter()
            .map(|input| {

                // let mut config = IOConfig::default() | config.root_config | path_config.map();

                // if let Some(path_config) = path_config {
                //     config = config | path_config.config;
                // }
                // config.merge(&self.io_config);

                // // (`--no-write` and `--output` take precedence over a configured output)
                // let destination = match &self.io {
                //     IOArgs::NoWrite(_) => OutputConfig::Nowhere,
                //     IOArgs::To(_, output) => OutputConfig::To(output.clone()),
                //     IOArgs::InPlace(_) => match path_config.and_then(|p| p.output.clone()) {
                //         Some(output) => OutputConfig::To(output),
                //         None => OutputConfig::InPlace,
                //     },
                // };
                // let to_stdout = match &destination {
                //     OutputConfig::InPlace => !input.is_file(),
                //     OutputConfig::To(output) => !output.is_file(),
                //     OutputConfig::Nowhere => false,
                // };
                // if to_stdout && (self.process.list_changed || self.process.diff.is_some()) {
                //     bail!("--list-changed and --diff cannot be used when writing output to stdout ({input})");
                // }
                // Ok((input, FileArg { config, destination }))
            })
            .collect()
    }
}

fn parse(mut parser: lexopt::Parser) -> Result<CliAction, lexopt::Error> {
    let mut args = CliArgs::default();
    let mut files: Vec<FileOrStream<In>> = vec![];
    let mut output: Option<FileOrStream<Out>> = None;
    let mut no_write = false;

    while let Some(arg) = parser.next()? {
        match arg {
            Short('h') | Long("help") => return Ok(CliAction::Help),
            Short('V') | Long("version") => return Ok(CliAction::Version),
            Value(arg) => {
                files.push(arg.into());
            }
            Short('c') | Long("config") => match args.process.config_file {
                ConfigFileArg::Discover => {
                    args.process.config_file = ConfigFileArg::Path(parser.value()?.into());
                }
                ConfigFileArg::Path(_) => {
                    return Err("--config cannot be specified more than once".into());
                }
                ConfigFileArg::Disabled => {
                    return Err("--config cannot be used with --no-config".into());
                }
            },
            Long("no-config") => match args.process.config_file {
                ConfigFileArg::Discover | ConfigFileArg::Disabled => {
                    args.process.config_file = ConfigFileArg::Disabled;
                }
                ConfigFileArg::Path(_) => {
                    return Err("--no-config cannot be used with --config".into());
                }
            },
            Short('o') | Long("output") => {
                output = Some(parser.value()?.into());
            }
            Short('p') | Long("prologue") => {
                args.io_config
                    .prologue
                    .push(parser.value()?.into_encoded_bytes());
            }
            Short('s') | Long("suffix") => {
                args.io_config.suffix = Some(parser.value()?.into_encoded_bytes());
            }
            Short('M') | Long("markers") => {
                args.io_config.markers = Some(MarkerConfig::from_bytes(
                    parser.value()?.as_encoded_bytes(),
                )?);
            }
            Short('C') | Long("no-checksums") => {
                args.io_config.output_checksums = Some(false);
            }
            Short('f') | Long("force") | Long("no-validate-checksums") => {
                args.io_config.verify_checksums = Some(false);
            }
            Short('e') | Long("exit-code") => {
                args.process.exit_code = true;
            }
            Short('W') | Long("no-write") => {
                no_write = true;
            }
            Long("check") => {
                args.process.exit_code = true;
                no_write = true;
            }
            Short('l') | Long("list-changed") => {
                args.process.list_changed = true;
            }
            Short('d') | Long("diff") => {
                let cmd = parser.optional_value().filter(|v| !v.is_empty());
                args.process.diff = Some(cmd.unwrap_or_else(|| DIFF_CMD_DEFAULT.into()));
            }
            _ => return Err(arg.unexpected()),
        }
    }

    args.io = match (no_write, output) {
        // (with no FILEs on the command line, the config may name some; see `Args::resolve_inputs`)
        (false, Some(_)) if files.is_empty() => return Err("--output requires a FILE".into()),
        // (--no-write takes precedence over --output, since nothing gets written)
        (true, _) => IOArgs::NoWrite(files),
        (false, Some(output)) => match <[_; 1]>::try_from(files) {
            Ok([input]) => IOArgs::To(input, output),
            Err(_) => return Err("--output can only be used with a single FILE".into()),
        },
        (false, None) => IOArgs::InPlace(files),
    };

    validate(&args)?;
    Ok(CliAction::Run(args))
}

/// Check for invalid combinations of arguments
fn validate(args: &CliArgs) -> Result<(), lexopt::Error> {
    if args.process.list_changed && args.process.diff.is_some() {
        return Err("--list-changed cannot be used with --diff".into());
    }
    // (otherwise file names or diffs would be mixed in with the output)
    if args.io.writes_stdout() {
        if args.process.list_changed {
            return Err("--list-changed cannot be used when writing output to stdout".into());
        }
        if args.process.diff.is_some() {
            return Err("--diff cannot be used when writing output to stdout".into());
        }
    }
    Ok(())
}

/// Parse the process's command line arguments
pub fn parse_env() -> Result<CliAction, lexopt::Error> {
    parse(lexopt::Parser::from_env())
}

// /// Parse the given arguments (excluding the program name)
// #[cfg(test)]
// pub fn parse_from<I: Into<std::ffi::OsString>>(
//     args: impl IntoIterator<Item = I>,
// ) -> Result<CliAction, lexopt::Error> {
//     parse(lexopt::Parser::from_args(args))
// }

// #[cfg(test)]
// mod tests {
//     use super::*;
//     use crate::args::markers::DEFAULT_MARKERS;

//     fn run_args(args: &[&str]) -> CliArgs {
//         match parse_from(args).unwrap() {
//             CliAction::Run(args) => args,
//             other => panic!("expected Run, got {other:?}"),
//         }
//     }

//     fn err(args: &[&str]) -> String {
//         parse_from(args).unwrap_err().to_string()
//     }

//     #[test]
//     fn defaults() {
//         let a = run_args(&["file.md"]);
//         assert!(a.io_config.prologue.is_empty());
//         assert_eq!(a.io_config.output_checksums, None);
//         assert_eq!(a.io_config.verify_checksums, None);
//         assert_eq!(a.io_config.suffix, None);
//         assert_eq!(a.io_config.markers, None);
//         assert_eq!(a.process.config_file, ConfigFileArg::Discover);
//         assert!(matches!(a.io, IOArgs::InPlace(_)));
//         assert!(!a.process.exit_code);
//         assert!(!a.process.list_changed);
//         assert!(a.process.diff.is_none());
//         assert!(matches!(a.io, IOArgs::InPlace(_)));
//         assert_eq!(a.io.inputs().len(), 1);
//         assert_eq!(a.io.inputs()[0].to_string(), "file.md");
//     }

//     #[test]
//     fn all_options() {
//         let a = run_args(&[
//             "-p",
//             "A=1",
//             "--prologue=B=2",
//             "-C",
//             "-f",
//             "-s",
//             " #",
//             "-M",
//             "<< >> <end>",
//             "-e",
//             "-W",
//             "-l",
//             "a.md",
//         ]);
//         assert_eq!(a.io_config.prologue, vec![b"A=1".to_vec(), b"B=2".to_vec()]);
//         assert_eq!(a.io_config.output_checksums, Some(false));
//         assert_eq!(a.io_config.verify_checksums, Some(false));
//         assert_eq!(a.io_config.suffix.as_deref(), Some(&b" #"[..]));
//         assert_eq!(a.io_config.markers.unwrap().to_string(), "<< >> <end>");
//         assert!(a.process.exit_code);
//         assert!(matches!(a.io, IOArgs::NoWrite(_)));
//         assert!(a.process.list_changed);
//         assert_eq!(a.io.inputs().len(), 1);

//         let a = run_args(&[
//             "--no-checksums",
//             "--no-validate-checksums",
//             "--markers=a b c",
//             "x",
//         ]);
//         assert_eq!(a.io_config.output_checksums, Some(false));
//         assert_eq!(a.io_config.verify_checksums, Some(false));
//         assert_eq!(a.io_config.markers.unwrap().to_string(), "a b c");
//         assert_eq!(
//             run_args(&["--force", "x"]).io_config.verify_checksums,
//             Some(false)
//         );
//     }

//     #[test]
//     fn check_and_diff() {
//         let a = run_args(&["--check", "--diff", "a.md", "b.md"]);
//         assert!(a.process.exit_code);
//         assert!(matches!(a.io, IOArgs::NoWrite(_)));
//         assert_eq!(a.process.diff, Some(DIFF_CMD_DEFAULT.into()));

//         let a = run_args(&["--check", "--diff=/usr/bin/diff -U3", "a.md", "b.md"]);
//         assert_eq!(a.process.diff, Some("/usr/bin/diff -U3".into()));

//         let a = run_args(&["-d", "a.md"]);
//         assert!(matches!(a.io, IOArgs::InPlace(_)));
//         assert_eq!(a.process.diff, Some(DIFF_CMD_DEFAULT.into()));

//         let a = run_args(&["-ddiff -u", "a.md"]);
//         assert_eq!(a.process.diff, Some("diff -u".into()));
//     }

//     #[test]
//     fn config_options() {
//         assert_eq!(
//             run_args(&["-c", "c.toml", "x"]).process.config_file,
//             ConfigFileArg::Path("c.toml".into())
//         );
//         assert_eq!(
//             run_args(&["--no-config", "x"]).process.config_file,
//             ConfigFileArg::Disabled
//         );
//         // files may come from the config instead
//         assert!(run_args(&[]).io.inputs().is_empty());
//     }

//     fn files_with(file: &str, args: &[&str]) -> Vec<(String, FileArg)> {
//         let file = ConfigFileContents::from_toml(file).unwrap();
//         let files = run_args(args).files(&file).unwrap();
//         files.into_iter().map(|(i, a)| (i.to_string(), a)).collect()
//     }

//     #[test]
//     fn files_layer_root_then_path_then_cli() {
//         let toml = r##"
//             prologue = ["root"]
//             suffix = "#root"
//             verify-checksums = false
//             [path."a.md"]
//             prologue = ["path"]
//             suffix = "#path"
//             [path."c.md"]
//         "##;
//         let files = files_with(toml, &["-p", "cli", "./a.md", "b.md"]);
//         let (a, b) = (&files[0].1.config, &files[1].1.config);
//         assert_eq!(
//             a.prologue,
//             [b"root".to_vec(), b"path".to_vec(), b"cli".to_vec()]
//         );
//         assert_eq!(a.suffix, b"#path");
//         assert_eq!(b.prologue, [b"root".to_vec(), b"cli".to_vec()]);
//         assert_eq!(b.suffix, b"#root");
//         assert!(!a.verify_checksums && !b.verify_checksums);
//         assert!(a.output_checksums);

//         // the command line overrides both
//         let files = files_with(toml, &["-s", "#cli", "-f", "a.md"]);
//         assert_eq!(files[0].1.config.suffix, b"#cli");

//         // with no inputs given, the config's named paths are used
//         let names: Vec<_> = files_with(toml, &[]).into_iter().map(|(n, _)| n).collect();
//         assert_eq!(names, ["a.md", "c.md"]);
//     }

//     #[test]
//     fn files_destinations() {
//         let toml = "[path.\"a.md\"]\noutput = \"out.md\"";
//         let dest = |args: &[&str]| files_with(toml, args).remove(0).1.destination;
//         assert!(matches!(dest(&["a.md"]), OutputConfig::To(o) if o.to_string() == "out.md"));
//         assert!(matches!(dest(&["b.md"]), OutputConfig::InPlace));
//         assert!(matches!(dest(&["-o", "x", "a.md"]), OutputConfig::To(o) if o.to_string() == "x"));
//         assert!(matches!(dest(&["-W", "a.md"]), OutputConfig::Nowhere));

//         let file = ConfigFileContents::from_toml("[path.\"a.md\"]\noutput = \"-\"").unwrap();
//         let err = run_args(&["-l", "a.md"]).files(&file).unwrap_err();
//         assert!(
//             err.to_string()
//                 .contains("cannot be used when writing output to stdout")
//         );
//         let err = run_args(&[])
//             .files(&ConfigFileContents::default())
//             .unwrap_err();
//         assert_eq!(err.to_string(), "at least one FILE is required");
//     }

//     #[test]
//     fn multiple_files() {
//         let a = run_args(&["a.md", "-", "--", "-weird-name"]);
//         let files: Vec<_> = a.io.inputs().iter().map(|f| f.to_string()).collect();
//         assert_eq!(files, ["a.md", "<stdin>", "-weird-name"]);
//     }

//     #[test]
//     fn help_and_version() {
//         assert!(matches!(parse_from(["-h"]), Ok(CliAction::Help)));
//         assert!(matches!(parse_from(["x", "--help"]), Ok(CliAction::Help)));
//         assert!(matches!(parse_from(["-V"]), Ok(CliAction::Version)));
//     }

//     #[test]
//     fn errors() {
//         assert_eq!(err(&["-o", "out"]), "--output requires a FILE");
//         assert_eq!(
//             err(&["--config", "c.toml", "--no-config", "x"]),
//             "--config cannot be used with --no-config"
//         );
//         assert!(err(&["--bogus", "x"]).contains("--bogus"));
//         assert!(err(&["x", "-o"]).contains("missing argument"));
//         assert!(err(&["--markers", "a b", "x"]).contains("expected exactly 3"));
//         assert_eq!(
//             err(&["-o", "out", "a", "b"]),
//             "--output can only be used with a single FILE"
//         );
//         assert_eq!(
//             err(&["-l", "-d", "a"]),
//             "--list-changed cannot be used with --diff"
//         );
//         assert_eq!(err(&["-", "-"]), "stdin (\"-\") can only be given once");
//     }

//     #[test]
//     fn stdout_conflicts() {
//         assert_eq!(
//             err(&["-l", "-"]),
//             "--list-changed cannot be used when writing output to stdout"
//         );
//         assert_eq!(
//             err(&["-d", "-o", "-", "a"]),
//             "--diff cannot be used when writing output to stdout"
//         );
//         // fine when not writing output
//         run_args(&["--check", "-l", "-"]);
//         run_args(&["-W", "-d", "-o", "-", "a"]);
//         // fine when writing to a file
//         run_args(&["-l", "-o", "out", "-"]);
//     }

//     #[test]
//     fn help_text_in_sync() {
//         assert!(HELP.contains(USAGE));
//         assert!(HELP.contains(&format!("(default: '{DEFAULT_MARKERS}')")));
//         assert!(HELP.contains(&format!("(default command: '{DIFF_CMD_DEFAULT}')")));
//     }
// }
