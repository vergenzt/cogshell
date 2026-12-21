use std::{
    borrow::Cow,
    ffi::OsString,
    fmt::{self, Display},
    fs::File,
    io,
    marker::PhantomData,
    path::{Path, PathBuf},
};

// https://rust-lang.github.io/api-guidelines/future-proofing.html#sealed-traits-protect-against-downstream-implementations-c-sealed
mod private {
    pub trait SealedInOrOut {}
    impl SealedInOrOut for super::In {}
    impl SealedInOrOut for super::Out {}
}

#[derive(Debug, Clone)]
pub struct In;

#[derive(Debug, Clone)]
pub struct Out;

pub trait InOrOut: private::SealedInOrOut + Clone {
    type Backward: InOrOut;
    type RWBox;
    const STREAM_LABEL: &'static str;
    fn open_stream() -> Self::RWBox;
    fn open_file(file: &Path) -> io::Result<Self::RWBox>;
}

macro_rules! impl_in_or_out {
    ($struct:path, $rw:path, $streamname:ident, $openfile:path, $rev_struct:ident) => {
        impl InOrOut for $struct {
            type Backward = $rev_struct;
            type RWBox = Box<dyn $rw>;
            const STREAM_LABEL: &'static str = concat!("<", stringify!($streamname), ">");
            fn open_stream() -> Self::RWBox {
                Box::new(io::$streamname())
            }
            fn open_file(file: &Path) -> io::Result<Self::RWBox> {
                Ok(Box::new($openfile(file)?))
            }
        }
    };
}

impl_in_or_out!(In, io::Read, stdin, File::open, Out);
impl_in_or_out!(Out, io::Write, stdout, File::create, In);

/// Represents an argument which can be either a file path or "-" for stdin/stdout.
/// The generic parameter `IO` is bound by `InOrOut` to be either `::In` or `::Out`.
#[derive(Debug, Clone)]
pub enum FileOrStream<IO: InOrOut> {
    File(PathBuf, PhantomData<IO>),
    Stream(PhantomData<IO>),
}

impl<IO: InOrOut> FileOrStream<IO> {
    /// Is this a file?
    pub fn is_file(&self) -> bool {
        matches!(self, FileOrStream::File(_, _))
    }

    /// Get a name for this stream suitable for display
    pub fn display_name(&self) -> Cow<'_, str> {
        match self {
            Self::File(path, _) => path.to_string_lossy(),
            Self::Stream(_) => Cow::Borrowed(IO::STREAM_LABEL),
        }
    }

    /// Get the raw bytes of this stream's name (e.g. for an env var value)
    pub fn name_bytes(&self) -> &[u8] {
        match self {
            Self::File(path, _) => path.as_os_str().as_encoded_bytes(),
            Self::Stream(_) => IO::STREAM_LABEL.as_bytes(),
        }
    }

    /// Get a handle to read/write the input/output
    pub fn open(&self) -> io::Result<IO::RWBox> {
        match self {
            Self::File(path, _) => IO::open_file(path),
            Self::Stream(_) => Ok(IO::open_stream()),
        }
    }

    /// Get an equivalent FileOrStream going in the other direction (write => read, & vice versa)
    pub fn reversed(&self) -> FileOrStream<IO::Backward> {
        match self {
            FileOrStream::File(path_buf, _) => FileOrStream::File(path_buf.clone(), PhantomData),
            FileOrStream::Stream(_) => FileOrStream::Stream(PhantomData),
        }
    }
}

impl<IO: InOrOut> From<OsString> for FileOrStream<IO> {
    /// Convert "-" into stdin or stdout, depending on stream type
    fn from(s: OsString) -> Self {
        if s == "-" {
            Self::Stream(PhantomData)
        } else {
            Self::File(PathBuf::from(s), PhantomData)
        }
    }
}

impl<IO: InOrOut> Display for FileOrStream<IO> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_name())
    }
}
