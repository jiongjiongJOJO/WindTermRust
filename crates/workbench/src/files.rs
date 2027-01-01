use std::{
    fs::{self, DirEntry, File},
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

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
    pub(crate) fn remote(parent: &Path, name: &str, kind: FileKind, size: u64) -> Self {
        Self {
            name: name.to_owned(),
            path: parent.join(name),
            kind,
            size,
        }
    }

    pub(crate) fn sort(entries: &mut [Self]) {
        entries.sort_by_cached_key(|e| (e.name.to_lowercase(), e.name.clone()));
    }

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
    InvalidListing,
    ListingTooLarge,
    SftpFailed,
    ModemFailed,
    Busy,
    Cancelled,
    AlreadyExists,
    NotFile,
    SizeMismatch,
    CleanupFailed,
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
            Self::InvalidListing => "invalid SFTP listing",
            Self::ListingTooLarge => "SFTP listing too large",
            Self::SftpFailed => "SFTP operation failed",
            Self::ModemFailed => "modem transfer interrupted or invalid frame",
            Self::Busy => "file operation in progress",
            Self::Cancelled => "file operation cancelled",
            Self::AlreadyExists => "destination already exists",
            Self::NotFile => "select a regular file",
            Self::SizeMismatch => "transferred file size changed",
            Self::CleanupFailed => "could not remove temporary remote file",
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
        let mut entries = fs::read_dir(self.resolve_existing(&self.current)?)?
            .map(|entry| entry.and_then(file_entry))
            .collect::<Result<Vec<_>, io::Error>>()?;
        FileEntry::sort(&mut entries);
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

    pub fn create_file(
        &self,
        name: impl AsRef<Path>,
        bytes: &[u8],
    ) -> Result<FileEntry, FileBrowserError> {
        let path = self.resolve_new(name)?;
        File::create_new(&path)
            .map_err(no_clobber)?
            .write_all(bytes)?;
        file_entry_from_path(path).map_err(Into::into)
    }

    pub fn rename(
        &self,
        from: impl AsRef<Path>,
        to: impl AsRef<Path>,
    ) -> Result<FileEntry, FileBrowserError> {
        let from = self.resolve_entry(from.as_ref())?;
        if from == self.root {
            return Err(FileBrowserError::OutsideRoot);
        }
        let to = self.resolve_new(to)?;
        match fs::symlink_metadata(&to) {
            Ok(_) => return Err(FileBrowserError::AlreadyExists),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        fs::rename(from, &to)?;
        file_entry_from_path(to).map_err(Into::into)
    }

    pub fn copy(
        &self,
        from: impl AsRef<Path>,
        to: impl AsRef<Path>,
    ) -> Result<FileEntry, FileBrowserError> {
        let (from, _) = self.resolve_upload(from.as_ref())?;
        let to = self.resolve_new(to)?;
        let mut temp =
            tempfile::NamedTempFile::new_in(to.parent().ok_or(FileBrowserError::InvalidPath)?)?;
        io::copy(&mut File::open(from)?, &mut temp)?;
        temp.persist_noclobber(&to)
            .map_err(|e| no_clobber(e.error))?;
        file_entry_from_path(to).map_err(Into::into)
    }

    pub fn delete(&self, path: impl AsRef<Path>) -> Result<(), FileBrowserError> {
        let path = self.resolve_entry(path.as_ref())?;
        if path == self.root {
            return Err(FileBrowserError::OutsideRoot);
        }
        if fs::symlink_metadata(&path)?.is_dir() {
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

    fn canonical_in_root(&self, path: &Path) -> Result<PathBuf, FileBrowserError> {
        let canonical = fs::canonicalize(path)?;
        if canonical.starts_with(&self.root) {
            Ok(canonical)
        } else {
            Err(FileBrowserError::OutsideRoot)
        }
    }

    // Mutating a directory entry must never dereference its final symlink.
    fn resolve_entry(&self, path: &Path) -> Result<PathBuf, FileBrowserError> {
        let path = self.resolve_new(path)?;
        fs::symlink_metadata(&path)?;
        Ok(path)
    }

    fn resolve_existing(&self, path: impl AsRef<Path>) -> Result<PathBuf, FileBrowserError> {
        self.canonical_in_root(&self.join_path(path.as_ref())?)
    }

    pub(crate) fn resolve_upload(&self, path: &Path) -> Result<(PathBuf, u64), FileBrowserError> {
        let path = self.join_path(path)?;
        let canonical = self.canonical_in_root(&path)?;
        // A selection may have become a link since the last directory refresh.
        // Inspect the directory entry itself, even for a link inside the root.
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() {
            return Err(FileBrowserError::NotFile);
        }
        Ok((canonical, meta.len()))
    }

    pub(crate) fn resolve_new(&self, path: impl AsRef<Path>) -> Result<PathBuf, FileBrowserError> {
        let path = self.join_path(path.as_ref())?;
        let parent = path.parent().ok_or(FileBrowserError::InvalidPath)?;
        let parent = self.canonical_in_root(parent)?;
        Ok(parent.join(path.file_name().ok_or(FileBrowserError::InvalidPath)?))
    }

    fn join_path(&self, path: &Path) -> Result<PathBuf, FileBrowserError> {
        if path.as_os_str().is_empty() {
            return Err(FileBrowserError::InvalidPath);
        }
        if path.is_absolute() {
            if self.has_root_prefix(path) {
                Ok(path.to_owned())
            } else {
                Err(FileBrowserError::OutsideRoot)
            }
        } else {
            if path
                .components()
                .any(|part| matches!(part, Component::ParentDir))
            {
                let candidate = self.current.join(path);
                if !candidate.starts_with(&self.root) {
                    return Err(FileBrowserError::OutsideRoot);
                }
            }
            Ok(self.current.join(path))
        }
    }

    fn has_root_prefix(&self, path: &Path) -> bool {
        if path.starts_with(&self.root) {
            return true;
        }
        // Windows canonicalize returns a verbatim prefix. Accept its ordinary
        // spelling for the lexical check only. Keep the original path so that
        // canonical_in_root still checks the resolved target or parent.
        #[cfg(windows)]
        {
            use std::path::Prefix;

            let mut input = path.components();
            let mut root = self.root.components();
            let (Some(Component::Prefix(a)), Some(Component::Prefix(b))) =
                (input.next(), root.next())
            else {
                return false;
            };
            let same_volume = match (a.kind(), b.kind()) {
                (Prefix::Disk(x), Prefix::VerbatimDisk(y)) => x == y,
                (Prefix::UNC(s, p), Prefix::VerbatimUNC(t, q)) => s == t && p == q,
                _ => false,
            };
            return same_volume && root.all(|part| input.next() == Some(part));
        }
        #[cfg(not(windows))]
        false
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

fn no_clobber(error: io::Error) -> FileBrowserError {
    if error.kind() == io::ErrorKind::AlreadyExists {
        FileBrowserError::AlreadyExists
    } else {
        error.into()
    }
}
