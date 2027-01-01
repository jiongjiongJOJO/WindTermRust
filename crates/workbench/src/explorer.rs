//! Per-session explorer state. Remote navigation and transfers share a single
//! worker slot so a late reply never changes the directory of a different job.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::{
    ConflictPolicy, FileBrowserError as Error, FileEntry, FileKind, LocalFileBrowser,
    RemoteSftpOperation, SftpClient, TransferDirection, TransferMethod, TransferProgress,
    TransferState, TransferTask, sftp::listable_name, transfer::Worker,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplorerSide {
    Local,
    Remote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplorerAction {
    SwitchSide,
    Move(isize),
    Enter,
    Parent,
    Refresh,
    Copy,
    ToggleMark,
    ToggleMethod,
    CycleConflict,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileEdit {
    CreateFile,
    CreateDirectory,
    Rename,
    CopyLocal,
    Delete,
}

#[derive(Default)]
struct Listing {
    entries: Vec<FileEntry>,
    cursor: usize,
    marks: BTreeSet<usize>,
}

impl Listing {
    fn selected(&self) -> Option<&FileEntry> {
        self.entries.get(self.cursor)
    }

    fn replace(&mut self, entries: Vec<FileEntry>) {
        self.cursor = self
            .selected()
            .and_then(|old| entries.iter().position(|e| e.path() == old.path()))
            .unwrap_or(0);
        self.marks.clear();
        self.entries = entries;
    }
}

enum Pending {
    List(PathBuf, Worker<Vec<FileEntry>>),
    Transfer(TransferTask),
    Edit(Worker<()>),
}

pub struct ExplorerPanel {
    browser: LocalFileBrowser,
    client: Option<SftpClient>,
    side: ExplorerSide,
    local: Listing,
    remote: Listing,
    remote_dir: Option<PathBuf>,
    pending: Option<Pending>,
    progress: Option<TransferProgress>,
    error: Option<Error>,
    conflict: ConflictPolicy,
}

impl ExplorerPanel {
    pub fn new(browser: LocalFileBrowser, client: Option<SftpClient>) -> Result<Self, Error> {
        let mut panel = Self {
            browser,
            client,
            side: ExplorerSide::Local,
            local: Listing::default(),
            remote: Listing::default(),
            remote_dir: None,
            pending: None,
            progress: None,
            error: None,
            conflict: ConflictPolicy::Fail,
        };
        panel.apply(ExplorerAction::Refresh)?;
        Ok(panel)
    }

    /// Copy dropped regular files using the browser's no-clobber path.
    /// Refresh after partial failure so completed copies are always visible.
    pub fn copy_into_local(&mut self, files: &[PathBuf]) -> Result<(), Error> {
        if self.side != ExplorerSide::Local || self.is_busy() {
            return Err(Error::Busy);
        }
        let result = files.iter().try_for_each(|path| {
            let name = path.file_name().ok_or(Error::InvalidPath)?;
            self.browser.copy(path, name).map(|_| ())
        });
        self.local.replace(self.browser.list()?);
        self.error = result.err();
        result
    }

    /// Navigate using the same confined browser and remote listing worker
    /// as keyboard navigation. Failed changes leave the last listing intact.
    pub fn navigate(&mut self, path: PathBuf) -> Result<(), Error> {
        if self.is_busy() {
            return Err(Error::Busy);
        }
        match self.side {
            ExplorerSide::Remote => self.load_remote(path),
            ExplorerSide::Local => {
                let mut browser = self.browser.clone();
                browser.change_dir(path)?;
                self.local.replace(browser.list()?);
                self.browser = browser;
                self.error = None;
                Ok(())
            }
        }
    }

    /// Start remote enumeration only after the user explicitly opens that side.
    pub fn open_remote(&mut self, client: SftpClient) -> Result<(), Error> {
        if self.is_busy() {
            return Err(Error::Busy);
        }
        self.client = Some(client);
        self.side = ExplorerSide::Remote;
        self.load_remote(self.directory(self.side).to_owned())
    }

    pub fn side(&self) -> ExplorerSide {
        self.side
    }

    pub fn has_remote(&self) -> bool {
        self.client.is_some()
    }

    pub fn directory(&self, side: ExplorerSide) -> &Path {
        match side {
            ExplorerSide::Local => self.browser.current(),
            ExplorerSide::Remote => self.remote_dir.as_deref().unwrap_or(Path::new(".")),
        }
    }

    fn listing(&self, side: ExplorerSide) -> &Listing {
        match side {
            ExplorerSide::Local => &self.local,
            ExplorerSide::Remote => &self.remote,
        }
    }

    pub fn entries(&self, side: ExplorerSide) -> &[FileEntry] {
        &self.listing(side).entries
    }

    pub fn selection(&self, side: ExplorerSide) -> Option<usize> {
        let listing = self.listing(side);
        listing.selected().map(|_| listing.cursor)
    }

    pub fn marked(&self, side: ExplorerSide, index: usize) -> bool {
        self.listing(side).marks.contains(&index)
    }

    pub fn method(&self) -> TransferMethod {
        self.client
            .as_ref()
            .map_or(TransferMethod::Sftp, SftpClient::method)
    }

    pub fn conflict(&self) -> ConflictPolicy {
        self.conflict
    }

    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn is_listing(&self) -> bool {
        matches!(self.pending, Some(Pending::List(..)))
    }

    pub fn progress(&self) -> Option<TransferProgress> {
        self.progress
    }

    pub fn error(&self) -> Option<Error> {
        self.error
    }

    pub fn handle(&mut self, action: ExplorerAction) -> Result<(), Error> {
        let result = self.apply(action);
        self.error = result.err();
        result
    }

    fn apply(&mut self, action: ExplorerAction) -> Result<(), Error> {
        use ExplorerAction::*;
        match action {
            SwitchSide if self.has_remote() => {
                self.side = match self.side {
                    ExplorerSide::Local => ExplorerSide::Remote,
                    ExplorerSide::Remote => ExplorerSide::Local,
                };
            }
            SwitchSide => return Err(Error::UnsupportedEndpoint),
            Move(delta) => {
                let listing = match self.side {
                    ExplorerSide::Local => &mut self.local,
                    ExplorerSide::Remote => &mut self.remote,
                };
                listing.cursor = listing
                    .cursor
                    .saturating_add_signed(delta)
                    .min(listing.entries.len().saturating_sub(1));
            }
            Cancel => match &self.pending {
                Some(Pending::List(_, worker)) => worker.cancel(),
                Some(Pending::Edit(worker)) => worker.cancel(),
                Some(Pending::Transfer(task)) => task.cancel(),
                None => {}
            },
            _ if self.is_busy() => return Err(Error::Busy),
            Refresh => {
                self.local.replace(self.browser.list()?);
                if self.has_remote() {
                    self.load_remote(self.directory(ExplorerSide::Remote).to_owned())?;
                }
            }
            Enter | Parent => {
                let child = if action == Enter {
                    let entry = self
                        .listing(self.side)
                        .selected()
                        .ok_or(Error::NotDirectory)?;
                    if entry.kind() != FileKind::Directory {
                        return Err(Error::NotDirectory);
                    }
                    Some(entry.path().to_owned())
                } else {
                    None
                };
                match self.side {
                    ExplorerSide::Local => {
                        let mut browser = self.browser.clone();
                        match child {
                            Some(path) => browser.change_dir(path)?,
                            None => browser.parent()?,
                        }
                        self.local.replace(browser.list()?);
                        self.browser = browser;
                    }
                    ExplorerSide::Remote => {
                        let mut path = self.directory(self.side).to_owned();
                        if let Some(child) = child {
                            path = child;
                        } else if path == Path::new(".") {
                            return Ok(());
                        } else {
                            path.pop();
                        }
                        self.load_remote(path)?;
                    }
                }
            }
            ToggleMark => {
                let listing = match self.side {
                    ExplorerSide::Local => &mut self.local,
                    ExplorerSide::Remote => &mut self.remote,
                };
                if listing.selected().is_some() && !listing.marks.insert(listing.cursor) {
                    listing.marks.remove(&listing.cursor);
                }
            }
            ToggleMethod => {
                let method = match self.method() {
                    TransferMethod::Scp => TransferMethod::Sftp,
                    TransferMethod::Sftp => TransferMethod::Scp,
                };
                self.client = Some(
                    self.client
                        .take()
                        .ok_or(Error::UnsupportedEndpoint)?
                        .with_method(method),
                );
            }
            CycleConflict => {
                self.conflict = match self.conflict {
                    ConflictPolicy::Fail => ConflictPolicy::Skip,
                    ConflictPolicy::Skip => ConflictPolicy::KeepBoth,
                    ConflictPolicy::KeepBoth => ConflictPolicy::Fail,
                };
            }
            Copy => {
                let client = self.client.as_ref().ok_or(Error::UnsupportedEndpoint)?;
                let dir = self.remote_dir.as_ref().ok_or(Error::InvalidListing)?;
                let listing = self.listing(self.side);
                let files: Vec<_> = if listing.marks.is_empty() {
                    vec![listing.selected().ok_or(Error::NotFile)?.clone()]
                } else {
                    listing
                        .marks
                        .iter()
                        .map(|&i| listing.entries[i].clone())
                        .collect()
                };
                let direction = if self.side == ExplorerSide::Local {
                    TransferDirection::Upload
                } else {
                    TransferDirection::Download
                };
                let mut task = if files.len() == 1
                    && files[0].kind() == FileKind::File
                    && self.conflict == ConflictPolicy::Fail
                {
                    let file = &files[0];
                    match self.side {
                        ExplorerSide::Local => {
                            if self
                                .remote
                                .entries
                                .iter()
                                .any(|entry| entry.name() == file.name())
                            {
                                return Err(Error::AlreadyExists);
                            }
                            client.upload(&self.browser, file.path(), dir.join(file.name()))?
                        }
                        ExplorerSide::Remote => {
                            client.download(&self.browser, file, file.name())?
                        }
                    }
                } else {
                    client.copy_selection(&self.browser, dir, direction, files, self.conflict)?
                };
                self.progress = Some(task.poll());
                self.pending = Some(Pending::Transfer(task));
            }
        }
        Ok(())
    }

    pub fn edit(&mut self, edit: FileEdit, name: &str) -> Result<(), Error> {
        let result = self.apply_edit(edit, name);
        self.error = result.err();
        result
    }

    fn apply_edit(&mut self, edit: FileEdit, name: &str) -> Result<(), Error> {
        use FileEdit::*;
        if self.is_busy() {
            return Err(Error::Busy);
        }
        let local_move = self.side == ExplorerSide::Local && matches!(edit, Rename | CopyLocal);
        if edit != Delete
            && !listable_name(name)
            && !(local_move
                && Path::new(name).file_name().is_some()
                && !name.chars().any(char::is_control))
        {
            return Err(Error::InvalidPath);
        }
        self.progress = None;
        let selected = self.listing(self.side).selected().ok_or(Error::InvalidPath);
        if self.side == ExplorerSide::Local {
            match edit {
                CreateFile => {
                    self.browser.create_file(name, b"")?;
                }
                CreateDirectory => {
                    self.browser.create_dir(name)?;
                }
                Rename => {
                    self.browser.rename(selected?.path(), name)?;
                }
                CopyLocal => {
                    self.browser.copy(selected?.path(), name)?;
                }
                Delete => self.browser.delete(selected?.path())?,
            }
            self.local.replace(self.browser.list()?);
            return Ok(());
        }
        let client = self.client.clone().ok_or(Error::UnsupportedEndpoint)?;
        let dir = self.remote_dir.clone().ok_or(Error::InvalidListing)?;
        let target = dir.join(name);
        let operation = match edit {
            CreateDirectory => RemoteSftpOperation::MakeDirectory { remote: target },
            CreateFile => {
                let mut task = client.create_file(target)?;
                self.progress = Some(task.poll());
                self.pending = Some(Pending::Transfer(task));
                return Ok(());
            }
            Rename => RemoteSftpOperation::Rename {
                from: selected?.path().into(),
                to: target,
            },
            Delete => {
                let remote = selected?.path().into();
                if selected?.kind() == FileKind::Directory {
                    RemoteSftpOperation::RemoveDirectory { remote }
                } else {
                    RemoteSftpOperation::Remove { remote }
                }
            }
            CopyLocal => return Err(Error::UnsupportedEndpoint),
        };
        let worker = Worker::spawn(move |control| {
            if let RemoteSftpOperation::Rename { to, .. } = &operation {
                if client
                    .list_with(&dir, || control.check())?
                    .iter()
                    .any(|e| e.path() == to)
                {
                    return Err(Error::AlreadyExists);
                }
            }
            let command = client.command(operation)?;
            control.finalize()?;
            command.execute()
        })?;
        self.pending = Some(Pending::Edit(worker));
        Ok(())
    }

    fn load_remote(&mut self, path: PathBuf) -> Result<(), Error> {
        let client = self.client.clone().ok_or(Error::UnsupportedEndpoint)?;
        let target = path.clone();
        let worker = Worker::spawn(move |control| client.list_with(&target, || control.check()))?;
        self.pending = Some(Pending::List(path, worker));
        Ok(())
    }

    /// Called by the renderer even for hidden panels. A failed navigation keeps
    /// the last complete listing and its matching directory together.
    pub fn poll(&mut self) {
        let Some(pending) = &mut self.pending else {
            return;
        };
        let result = match pending {
            Pending::List(path, worker) => {
                let Some(result) = worker.poll() else { return };
                result.map(|entries| {
                    self.remote_dir = Some(path.clone());
                    self.remote.replace(entries);
                })
            }
            Pending::Edit(worker) => {
                let Some(result) = worker.poll() else { return };
                if result.is_ok() {
                    self.pending = None;
                    self.error = self
                        .load_remote(self.directory(ExplorerSide::Remote).to_owned())
                        .err();
                    return;
                }
                result
            }
            Pending::Transfer(task) => {
                let progress = task.poll();
                self.progress = Some(progress);
                match progress.state {
                    TransferState::Succeeded => match progress.direction {
                        TransferDirection::Upload => {
                            self.pending = None;
                            self.error = self
                                .load_remote(self.directory(ExplorerSide::Remote).to_owned())
                                .err();
                            return;
                        }
                        TransferDirection::Download => self
                            .browser
                            .list()
                            .map(|entries| self.local.replace(entries)),
                    },
                    TransferState::Cancelled => Ok(()),
                    TransferState::Failed(error) => Err(error),
                    _ => return,
                }
            }
        };
        self.pending = None;
        self.error = result.err();
    }
}

#[cfg(test)]
mod desktop_tests {
    use super::*;
    #[test]
    fn dropped_files_are_never_overwritten_and_failed_navigation_preserves_directory() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        std::fs::create_dir(&target).unwrap();
        let source = dir.path().join("文档");
        std::fs::write(&source, b"before").unwrap();
        let mut panel =
            ExplorerPanel::new(LocalFileBrowser::new(dir.path()).unwrap(), None).unwrap();
        panel.navigate(target.clone()).unwrap();
        panel
            .copy_into_local(std::slice::from_ref(&source))
            .unwrap();
        std::fs::write(&source, b"after").unwrap();
        assert!(panel.copy_into_local(&[source]).is_err());
        assert_eq!(std::fs::read(target.join("文档")).unwrap(), b"before");
        assert!(panel.navigate(target.join("missing")).is_err());
        assert_eq!(
            panel.directory(ExplorerSide::Local),
            target.canonicalize().unwrap()
        );
        assert_eq!(panel.entries(ExplorerSide::Local).len(), 1);
    }
}
