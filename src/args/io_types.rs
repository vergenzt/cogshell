use std::{
    ffi::{OsStr, OsString},
    fmt::{self, Display},
    fs::{self, File},
    io::{self, Write},
    marker::PhantomData,
    ops::Deref,
    path::{Path, PathBuf},
};

use atomic_write_file::AtomicWriteFile;
use serde::Deserialize;

// https://rust-lang.github.io/api-guidelines/future-proofing.html#sealed-traits-protect-against-downstream-implementations-c-sealed
mod private {
    pub trait SealedInOrOut {}
    impl SealedInOrOut for super::In {}
    impl SealedInOrOut for super::Out {}
}

#[derive(Debug, Clone, Deserialize)]
pub struct In;

#[derive(Debug, Clone, Deserialize)]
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

/// Represents an argument which must be a file path.
#[derive(Debug, Clone, Deserialize)]
pub struct FileArg<IO: InOrOut> {
    path: PathBuf,
    io: PhantomData<IO>,
}

impl<IO: InOrOut> From<PathBuf> for FileArg<IO> {
    fn from(value: PathBuf) -> Self {
        Self {
            path: value,
            io: PhantomData,
        }
    }
}

impl<IO: InOrOut> Deref for FileArg<IO> {
    type Target = PathBuf;
    fn deref(&self) -> &Self::Target {
        &self.path
    }
}

impl<IO: InOrOut> AsRef<Path> for FileArg<IO> {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl<IO: InOrOut> From<FileArg<IO>> for FileOrStream<IO> {
    fn from(value: FileArg<IO>) -> Self {
        FileOrStream::File(value)
    }
}

impl<IO: InOrOut> From<PathBuf> for FileOrStream<IO> {
    fn from(value: PathBuf) -> Self {
        FileOrStream::File(FileArg::from(value))
    }
}

/// Represents an argument which can be either a file path or "-" for stdin/stdout.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum FileOrStream<IO: InOrOut> {
    File(FileArg<IO>),
    #[serde(skip)]
    Stream(PhantomData<IO>),
}

impl<IO: InOrOut> FileOrStream<IO> {
    /// Is this a file?
    pub fn is_file(&self) -> bool {
        matches!(self, FileOrStream::File(_))
    }

    /// Get this stream's name: its path, or e.g. `<stdin>` (also see `Display`, for a lossy string version)
    pub fn name(&self) -> &OsStr {
        match self {
            Self::File(path) => path.as_os_str(),
            Self::Stream(_) => OsStr::new(IO::STREAM_LABEL),
        }
    }

    /// Get a handle to read/write the input/output
    pub fn open(&self) -> io::Result<IO::RWBox> {
        match self {
            Self::File(path) => IO::open_file(path),
            Self::Stream(_) => Ok(IO::open_stream()),
        }
    }

    /// Get an equivalent FileOrStream going in the other direction (write => read, & vice versa)
    pub fn reversed(&self) -> FileOrStream<IO::Backward> {
        match self {
            FileOrStream::File(path) => FileOrStream::File(FileArg::from(path.deref().clone())),
            FileOrStream::Stream(_) => FileOrStream::Stream(PhantomData),
        }
    }
}

impl FileOrStream<In> {
    /// Get a seekable file path at which an external command can read this input's `content`. Files are used as-is, but stdin can't
    /// be re-read, so its content is written to a file in `temp_dir`.
    pub fn as_file(&self, content: &[u8], temp_dir: &Path) -> io::Result<PathBuf> {
        match self {
            // (relative paths get a "./" prefix so names starting with "-" aren't mistaken for options, even by custom
            // commands)
            Self::File(path) => Ok(Path::new(".").join(path)),
            Self::Stream(_) => {
                let path = temp_dir.join(self.name());
                fs::write(&path, content)?;
                Ok(path)
            }
        }
    }
}

impl FileOrStream<Out> {
    /// Write content to a file (atomically, preserving the permissions of any existing file) or stdout
    pub fn write_all(&self, content: &[u8]) -> io::Result<()> {
        match self {
            Self::File(path) => {
                let mut file = AtomicWriteFile::open(path)?;
                file.write_all(content)?;
                file.commit()
            }
            Self::Stream(_) => {
                let mut stdout = io::stdout().lock();
                stdout.write_all(content)?;
                stdout.flush()
            }
        }
    }
}

impl<IO: InOrOut> From<OsString> for FileOrStream<IO> {
    /// Convert "-" into stdin or stdout, depending on stream type
    fn from(s: OsString) -> Self {
        if s == "-" {
            Self::Stream(PhantomData)
        } else {
            Self::File(PathBuf::from(s).into())
        }
    }
}

impl<IO: InOrOut> Display for FileOrStream<IO> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name().display().fmt(f)
    }
}
