pub mod io;

use std::ffi::OsString;

use bpaf::Bpaf as ArgParser;

use io::{FileOrStream, In, Out};

use crate::config::MarkerConfig;

/// CogShell: Generate parts of files with shell scripts
#[derive(ArgParser, Debug, Clone)]
#[bpaf(options, version)]
pub struct Args {
    /// Write the output to OUTNAME ("-" for stdout) instead of modifying FILE in place
    #[bpaf(long("output"), short('o'), argument("OUTNAME"))]
    pub output: Option<FileOrStream<Out>>,

    /// Shell code run once per file (in the same shell) before the first block. May be repeated.
    #[bpaf(long("prologue"), short('p'), argument::<OsString>("PROLOGUE"), map(OsString::into_encoded_bytes), many)]
    pub prologue: Vec<Vec<u8>>,

    /// Append a checksum after each output end marker, to detect manual edits to generated output
    #[bpaf(long("checksum"), short('c'), switch)]
    pub checksum: bool,

    /// Append SUFFIX to each non-blank line of generated output
    #[bpaf(long("suffix"), short('s'), argument::<OsString>("SUFFIX"), map(OsString::into_encoded_bytes), fallback(Vec::new()))]
    pub suffix: Vec<u8>,

    /// The three markers delimiting CogShell blocks, separated by spaces: program start, program end, and output end
    #[bpaf(
        long("markers"),
        argument::<MarkerConfig>("'START END END-OUTPUT'"),
        fallback(MarkerConfig::default()),
        display_fallback
    )]
    pub markers: MarkerConfig,

    /// Files to process ("-" for stdin)
    #[bpaf(positional::<FileOrStream<In>>("FILE"), some("at least one FILE is required"))]
    pub files: Vec<FileOrStream<In>>,
}
