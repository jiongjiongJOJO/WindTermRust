use std::{
    ffi::OsString,
    fs::{self, DirEntry, File},
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

use windterm_protocol::Endpoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    File,
    Directory,
    Symlink,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    name: String,
    path: PathBuf,
    kind: FileKind,
    size: u64,
}

impl FileEntry {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn kind(&self) -> FileKind {
        self.kind
    }

    pub fn size(&self) -> u64 {
        self.size
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileBrowserError {
    Io(io::ErrorKind),
    RootNotDirectory,
    InvalidPath,
    OutsideRoot,
    NotDirectory,
    CannotDeleteDirectory,
    UnsupportedEndpoint,
}

impl From<io::Error> for FileBrowserError {
    fn from(value: io::Error) -> Self {
        Self::Io(value.kind())
    }
}

impl std::fmt::Display for FileBrowserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Io(kind) => return write!(f, "file browser I/O error ({kind})"),
            Self::RootNotDirectory => "file browser root is not a directory",
            Self::InvalidPath => "file browser path is invalid",
            Self::OutsideRoot => "file browser path leaves its root",
            Self::NotDirectory => "file browser path is not a directory",
            Self::CannotDeleteDirectory => "directories must be empty before deletion",
            Self::UnsupportedEndpoint => "remote file browser needs an SFTP endpoint",
        })
    }
}

impl std::error::Error for FileBrowserError {}

/// A root-confined local browser. Every operation re-checks canonical paths,
/// which prevents a symlink from escaping the selected workspace directory.
#[derive(Clone, Debug)]
pub struct LocalFileBrowser {
    root: PathBuf,
    current: PathBuf,
}

impl LocalFileBrowser {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, FileBrowserError> {
        let root = fs::canonicalize(root)?;
        if !root.is_dir() {
            return Err(FileBrowserError::RootNotDirectory);
        }
        Ok(Self {
            root: root.clone(),
            current: root,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn current(&self) -> &Path {
        &self.current
    }

    pub fn list(&self) -> Result<Vec<FileEntry>, FileBrowserError> {
        let mut entries = fs::read_dir(&self.current)?
            .map(|entry| entry.and_then(file_entry))
            .collect::<Result<Vec<_>, io::Error>>()?;
        entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name)));
        Ok(entries)
    }

    pub fn change_dir(&mut self, path: impl AsRef<Path>) -> Result<(), FileBrowserError> {
        let path = self.resolve_existing(path)?;
        if !path.is_dir() {
            return Err(FileBrowserError::NotDirectory);
        }
        self.current = path;
        Ok(())
    }

    pub fn parent(&mut self) -> Result<(), FileBrowserError> {
        if self.current != self.root {
            let parent = self
                .current
                .parent()
                .ok_or(FileBrowserError::OutsideRoot)?
                .to_owned();
            self.change_dir(parent)
        } else {
            Ok(())
        }
    }

    pub fn create_dir(&self, name: impl AsRef<Path>) -> Result<FileEntry, FileBrowserError> {
        let path = self.resolve_new(name)?;
        fs::create_dir(&path)?;
        file_entry_from_path(path).map_err(Into::into)
    }

    pub fn create_file(&self, name: impl AsRef<Path>, bytes: &[u8]) -> Result<FileEntry, FileBrowserError> {
        let path = self.resolve_new(name)?;
        File::create(&path)?.write_all(bytes)?;
        file_entry_from_path(path).map_err(Into::into)
    }

    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<FileEntry, FileBrowserError> {
        let from = self.resolve_existing(from)?;
        if from == self.root {
            return Err(FileBrowserError::OutsideRoot);
        }
        let to = self.resolve_new(to)?;
        fs::rename(from, &to)?;
        file_entry_from_path(to).map_err(Into::into)
    }

    pub fn copy(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<FileEntry, FileBrowserError> {
        let from = self.resolve_existing(from)?;
        let to = self.resolve_new(to)?;
        if from.is_dir() {
            return Err(FileBrowserError::InvalidPath);
        }
        fs::copy(from, &to)?;
        file_entry_from_path(to).map_err(Into::into)
    }

    pub fn delete(&self, path: impl AsRef<Path>) -> Result<(), FileBrowserError> {
        let path = self.resolve_existing(path)?;
        if path == self.root {
            return Err(FileBrowserError::OutsideRoot);
        }
        if path.is_dir() {
            fs::remove_dir(path).map_err(|error| {
                if error.kind() == io::ErrorKind::DirectoryNotEmpty {
                    FileBrowserError::CannotDeleteDirectory
                } else {
                    error.into()
                }
            })
        } else {
            fs::remove_file(path).map_err(Into::into)
        }
    }

    fn resolve_existing(&self, path: impl AsRef<Path>) -> Result<PathBuf, FileBrowserError> {
        let path = self.join_path(path.as_ref())?;
        let canonical = fs::canonicalize(path)?;
        if canonical.starts_with(&self.root) {
            Ok(canonical)
        } else {
            Err(FileBrowserError::OutsideRoot)
        }
    }

    fn resolve_new(&self, path: impl AsRef<Path>) -> Result<PathBuf, FileBrowserError> {
        let path = self.join_path(path.as_ref())?;
        let parent = path.parent().ok_or(FileBrowserError::InvalidPath)?;
        let parent = fs::canonicalize(parent)?;
        if !parent.starts_with(&self.root) {
            return Err(FileBrowserError::OutsideRoot);
        }
        Ok(parent.join(path.file_name().ok_or(FileBrowserError::InvalidPath)?))
    }

    fn join_path(&self, path: &Path) -> Result<PathBuf, FileBrowserError> {
        if path.as_os_str().is_empty() {
            return Err(FileBrowserError::InvalidPath);
        }
        if path.is_absolute() {
            if path.starts_with(&self.root) {
                Ok(path.to_owned())
            } else {
                Err(FileBrowserError::OutsideRoot)
            }
        } else {
            if path.components().any(|part| matches!(part, Component::ParentDir)) {
                let candidate = self.current.join(path);
                if !candidate.starts_with(&self.root) {
                    return Err(FileBrowserError::OutsideRoot);
                }
            }
            Ok(self.current.join(path))
        }
    }
}

fn file_entry(entry: DirEntry) -> io::Result<FileEntry> {
    file_entry_from_path(entry.path())
}

fn file_entry_from_path(path: PathBuf) -> io::Result<FileEntry> {
    let metadata = fs::symlink_metadata(&path)?;
    let file_type = metadata.file_type();
    let kind = if file_type.is_symlink() {
        FileKind::Symlink
    } else if file_type.is_dir() {
        FileKind::Directory
    } else if file_type.is_file() {
        FileKind::File
    } else {
        FileKind::Other
    };
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "non-UTF-8 file name"))?
        .to_owned();
    Ok(FileEntry {
        name,
        path,
        kind,
        size: metadata.len(),
    })
}

/// A safe, non-interactive OpenSSH SFTP request. It is intentionally a command
/// description rather than an executor, leaving process lifetime and auth to
/// the application while keeping credentials out of this crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteSftpCommand {
    program: OsString,
    args: Vec<OsString>,
    script: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteSftpOperation {
    List { remote: PathBuf },
    Upload { local: PathBuf, remote: PathBuf },
    Download { remote: PathBuf, local: PathBuf },
    Rename { from: PathBuf, to: PathBuf },
    Remove { remote: PathBuf },
    MakeDirectory { remote: PathBuf },
}

impl RemoteSftpCommand {
    pub fn build(endpoint: &Endpoint, operation: RemoteSftpOperation) -> Result<Self, FileBrowserError> {
        let Endpoint::Sftp { host, port } = endpoint else {
            return Err(FileBrowserError::UnsupportedEndpoint);
        };
        endpoint.validate().map_err(|_| FileBrowserError::UnsupportedEndpoint)?;
        let mut args = vec!["-q".into(), "-oBatchMode=yes".into(), "-oStrictHostKeyChecking=yes".into(), "-oConnectTimeout=10".into(), "-oClearAllForwardings=yes".into(), "-oPermitLocalCommand=no".into()];
        if let Some(port) = port {
            args.extend(["-P".into(), port.to_string().into()]);
        }
        let destination = host
            .parse::<std::net::Ipv6Addr>()
            .map_or_else(|_| host.clone(), |address| format!("[{address}]"));
        args.push(destination.into());
        let script = match operation {
            RemoteSftpOperation::List { remote } => format!("ls -1 {}\n", quote_path(&remote)),
            RemoteSftpOperation::Upload { local, remote } => format!("put {} {}\n", quote_path(&local), quote_path(&remote)),
            RemoteSftpOperation::Download { remote, local } => format!("get {} {}\n", quote_path(&remote), quote_path(&local)),
            RemoteSftpOperation::Rename { from, to } => format!("rename {} {}\n", quote_path(&from), quote_path(&to)),
            RemoteSftpOperation::Remove { remote } => format!("rm {}\n", quote_path(&remote)),
            RemoteSftpOperation::MakeDirectory { remote } => format!("mkdir {}\n", quote_path(&remote)),
        };
        Ok(Self {
            program: "sftp".into(),
            args,
            script: script.into_bytes(),
        })
    }

    pub fn program(&self) -> &std::ffi::OsStr {
        &self.program
    }

    pub fn args(&self) -> &[OsString] {
        &self.args
    }

    pub fn script(&self) -> &[u8] {
        &self.script
    }
}

fn quote_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    format!("'{}'", path.replace('\'', "'\\''"))
}

