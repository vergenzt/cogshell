use std::slice;

use crate::args::io_config::IOConfig;

use super::io_types::{FileOrStream, In, Out};

/// The modes of input/output processing and their arguments
#[derive(Debug, Clone)]
pub enum IOArgs {
    /// Write each input's result back to itself (stdin's goes to stdout)
    InPlace(Vec<FileOrStream<In>>),
    /// Execute the inputs, but write results nowhere
    NoWrite(Vec<FileOrStream<In>>),
    /// Write a single input's result to a different output
    To(FileOrStream<In>, FileOrStream<Out>),
}

impl Default for IOArgs {
    fn default() -> Self {
        Self::InPlace(vec![])
    }
}

impl IOArgs {
    // /// The inputs to process
    // pub fn inputs(&self) -> Option<&[FileOrStream<In>]> {
    //     match self {
    //         Self::InPlace(files) | Self::NoWrite(files) => {
    //             Some(&files[..]).filter(|f| !f.is_empty())
    //         }
    //         Self::To(input, _) => Some(slice::from_ref(input)),
    //     }
    // }

    // /// Where the result for `source` is written, if anywhere
    // pub fn output_for(&self, source: &FileOrStream<In>) -> Option<FileOrStream<Out>> {
    //     match self {
    //         Self::InPlace(_) => Some(source.reversed()),
    //         Self::NoWrite(_) => None,
    //         Self::To(_, output) => Some(output.clone()),
    //     }
    // }

    // /// Will any result be written to stdout?
    // pub fn writes_stdout(&self) -> bool {
    //     self.inputs()
    //         .iter()
    //         .any(|input| matches!(self.output_for(input), Some(FileOrStream::Stream(_))))
    // }
}

/// Everything needed to process one input, after layering the command line over any config file
#[derive(Debug, Clone)]
pub struct IOArgConfigured {
    pub input: FileOrStream<In>,
    pub config: IOConfig,
    pub output: Option<FileOrStream<Out>>,
}
