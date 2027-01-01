//! Per-session explorer state. Remote navigation and transfers share a single
//! worker slot so a late reply never changes the directory of a different job.

use std::path::{Path, PathBuf};

use crate::{
    FileBrowserError as Error, FileEntry, FileKind, LocalFileBrowser, SftpClient,
    TransferDirection, TransferProgress, TransferState, TransferTask, transfer::Worker,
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
    Cancel,
}

#[derive(Default)]
struct Listing {
    entries: Vec<FileEntry>,
    cursor: usize,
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
        self.entries = entries;
    }
}

enum Pending {
    List(PathBuf, Worker<Vec<FileEntry>>),
    Transfer(TransferTask),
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
        };
        panel.apply(ExplorerAction::Refresh)?;
        Ok(panel)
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
            Copy => {
                let client = self.client.as_ref().ok_or(Error::UnsupportedEndpoint)?;
                let dir = self.remote_dir.as_ref().ok_or(Error::InvalidListing)?;
                let file = self.listing(self.side).selected().ok_or(Error::NotFile)?;
                if file.kind() != FileKind::File {
                    return Err(Error::NotFile);
                }
                let mut task = match self.side {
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
                    ExplorerSide::Remote => client.download(&self.browser, file, file.name())?,
                };
                self.progress = Some(task.poll());
                self.pending = Some(Pending::Transfer(task));
            }
        }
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
