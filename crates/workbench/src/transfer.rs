//! Background file copies. Only the last publication step touches the
//! destination name. Discarding an active task cancels it and waits for cleanup.

use std::{
    fs, io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{
    FileBrowserError as Error, FileEntry, FileKind, LocalFileBrowser, RemoteSftpOperation,
    SftpClient,
    sftp::{REQUEST_TIMEOUT, listable_name, parse_row, quote_path},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferDirection {
    Upload,
    Download,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferState {
    Running,
    Cancelling,
    Finalizing,
    Succeeded,
    Cancelled,
    Failed(Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferProgress {
    pub direction: TransferDirection,
    pub transferred: u64,
    pub total: u64,
    pub state: TransferState,
}

const RUNNING: u8 = 0;
const CANCELLED: u8 = 1;
const FINALIZING: u8 = 2;

#[derive(Default)]
pub(crate) struct Control {
    phase: AtomicU8,
    bytes: AtomicU64,
    total: AtomicU64,
}

impl Control {
    pub(crate) fn check(&self) -> Result<(), Error> {
        if self.phase.load(Ordering::Acquire) == CANCELLED {
            return Err(Error::Cancelled);
        }
        Ok(())
    }

    // A cancellation that wins this race guarantees no publication.
    pub(crate) fn finalize(&self) -> Result<(), Error> {
        self.phase
            .compare_exchange(RUNNING, FINALIZING, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|_| Error::Cancelled)
    }
}

pub(crate) struct Worker<T> {
    control: Arc<Control>,
    handle: Option<JoinHandle<Result<T, Error>>>,
}

impl<T: Send + 'static> Worker<T> {
    pub(crate) fn spawn(
        work: impl FnOnce(&Control) -> Result<T, Error> + Send + 'static,
    ) -> Result<Self, Error> {
        let control = Arc::new(Control::default());
        let worker = control.clone();
        let handle = thread::Builder::new().spawn(move || work(&worker))?;
        Ok(Self {
            control,
            handle: Some(handle),
        })
    }
}

impl<T> Worker<T> {
    pub(crate) fn cancel(&self) {
        let _ = self.control.phase.compare_exchange(
            RUNNING,
            CANCELLED,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    pub(crate) fn poll(&mut self) -> Option<Result<T, Error>> {
        if self.handle.as_ref()?.is_finished() {
            self.join()
        } else {
            None
        }
    }

    fn join(&mut self) -> Option<Result<T, Error>> {
        Some(self.handle.take()?.join().unwrap_or(Err(Error::SftpFailed)))
    }
}

impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        self.cancel();
        self.join();
    }
}

pub struct TransferTask {
    worker: Worker<()>,
    progress: TransferProgress,
}

impl TransferTask {
    fn spawn(
        direction: TransferDirection,
        total: u64,
        work: impl FnOnce(&Control) -> Result<(), Error> + Send + 'static,
    ) -> Result<Self, Error> {
        Ok(Self {
            worker: Worker::spawn(work)?,
            progress: TransferProgress {
                direction,
                total,
                transferred: 0,
                state: TransferState::Running,
            },
        })
    }

    pub fn cancel(&self) {
        self.worker.cancel();
    }

    /// Nonblocking. Terminal results remain available on subsequent polls.
    pub fn poll(&mut self) -> TransferProgress {
        if let Some(result) = self.worker.poll() {
            self.finish(result);
        } else if self.worker.handle.is_some() {
            self.progress.transferred = self.worker.control.bytes.load(Ordering::Relaxed);
            self.progress.state = match self.worker.control.phase.load(Ordering::Acquire) {
                CANCELLED => TransferState::Cancelling,
                FINALIZING => TransferState::Finalizing,
                _ => TransferState::Running,
            };
        }
        self.progress.total = self
            .progress
            .total
            .max(self.worker.control.total.load(Ordering::Relaxed));
        self.progress
    }

    pub fn wait(&mut self) -> TransferProgress {
        if let Some(result) = self.worker.join() {
            self.finish(result);
        }
        self.progress.total = self
            .progress
            .total
            .max(self.worker.control.total.load(Ordering::Relaxed));
        self.progress
    }

    fn finish(&mut self, result: Result<(), Error>) {
        self.progress.transferred = self.worker.control.bytes.load(Ordering::Relaxed);
        self.progress.state = match result {
            Ok(()) => TransferState::Succeeded,
            Err(Error::Cancelled) => TransferState::Cancelled,
            Err(error) => TransferState::Failed(error),
        };
    }
}

type CopyWork = Box<dyn FnOnce(&Control, u64, bool) -> Result<(), Error> + Send>;
struct CopyJob {
    total: u64,
    run: CopyWork,
}

impl CopyJob {
    fn start(self, direction: TransferDirection) -> Result<TransferTask, Error> {
        TransferTask::spawn(direction, self.total, move |control| {
            (self.run)(control, 0, true)
        })
    }
}

impl SftpClient {
    pub fn download(
        &self,
        browser: &LocalFileBrowser,
        remote: &FileEntry,
        local: impl AsRef<Path>,
    ) -> Result<TransferTask, Error> {
        self.prepare_download(browser, remote, local.as_ref())?
            .start(TransferDirection::Download)
    }

    fn prepare_download(
        &self,
        browser: &LocalFileBrowser,
        remote: &FileEntry,
        local: &Path,
    ) -> Result<CopyJob, Error> {
        if remote.kind() != FileKind::File {
            return Err(Error::NotFile);
        }
        let dest = browser.resolve_new(local)?;
        match fs::symlink_metadata(&dest) {
            Ok(_) => return Err(Error::AlreadyExists),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let parent = dest.parent().ok_or(Error::InvalidPath)?;
        let temp = tempfile::Builder::new()
            .prefix(".windterm-")
            .suffix(".part")
            .tempfile_in(parent)?;
        let command = self.payload(RemoteSftpOperation::Download {
            remote: remote.path().to_owned(),
            local: temp.path().to_owned(),
        })?;
        let total = remote.size();
        Ok(CopyJob {
            total,
            run: Box::new(move |control, offset, last| {
                command.run(None, || {
                    control.check()?;
                    let size = temp.as_file().metadata()?.len();
                    if size > total {
                        return Err(Error::SizeMismatch);
                    }
                    control.bytes.store(offset + size, Ordering::Relaxed);
                    Ok(())
                })?;
                if temp.as_file().metadata()?.len() != total {
                    return Err(Error::SizeMismatch);
                }
                control.bytes.store(offset + total, Ordering::Relaxed);
                if last {
                    control.finalize()?;
                } else {
                    control.check()?;
                }
                temp.persist_noclobber(dest)
                    .map_err(|e| match e.error.kind() {
                        io::ErrorKind::AlreadyExists => Error::AlreadyExists,
                        _ => e.error.into(),
                    })?;
                Ok(())
            }),
        })
    }

    /// Publish an empty file with the same no-clobber semantics as an upload.
    pub fn create_file(&self, remote: impl AsRef<Path>) -> Result<TransferTask, Error> {
        let dir = tempfile::tempdir()?;
        let browser = LocalFileBrowser::new(dir.path())?;
        let file = browser.create_file("empty", b"")?;
        let job = self.prepare_upload(&browser, file.path(), remote.as_ref())?;
        TransferTask::spawn(TransferDirection::Upload, 0, move |control| {
            let _dir = dir;
            (job.run)(control, 0, true)
        })
    }

    pub fn upload(
        &self,
        browser: &LocalFileBrowser,
        local: impl AsRef<Path>,
        remote: impl AsRef<Path>,
    ) -> Result<TransferTask, Error> {
        self.prepare_upload(browser, local.as_ref(), remote.as_ref())?
            .start(TransferDirection::Upload)
    }

    fn prepare_upload(
        &self,
        browser: &LocalFileBrowser,
        local: &Path,
        remote: &Path,
    ) -> Result<CopyJob, Error> {
        let (local, total) = browser.resolve_upload(local)?;
        let parent = remote.parent().ok_or(Error::InvalidPath)?;
        let name = remote
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(Error::InvalidPath)?;
        if !listable_name(name) {
            return Err(Error::InvalidPath);
        }
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|_| Error::Io(io::ErrorKind::Other))?;
        let stage = parent.join(format!(
            ".windterm-{:032x}.part",
            u128::from_le_bytes(random)
        ));
        let staged = quote_path(&stage)?;
        let put = self.payload(RemoteSftpOperation::Upload {
            local,
            remote: stage.clone(),
        })?;
        let stat = self.batch(format!("@ls -ln {staged}\n"))?;
        let scp = self.method() == crate::TransferMethod::Scp;
        let put = if scp { put } else { put.then(&stat) };
        // OpenSSH's rename can replace an existing file. Hard-link publication
        // fails atomically on conflicts, including a race with a different tab.
        let link = self.batch(format!("@ln {staged} {}\n", quote_path(remote)?))?;
        let cleanup_client = self.clone();
        let cleanup_dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        }
        .to_owned();
        let stage_name = stage.file_name().unwrap().to_owned();
        let remove = self.command(RemoteSftpOperation::Remove { remote: stage })?;
        Ok(CopyJob {
            total,
            run: Box::new(move |control, offset, last| {
                control.check()?;
                let mut last_stat = Instant::now();
                let result = (|| {
                    let output = put.run(None, || {
                        control.check()?;
                        // A batch client has no progress meter. Sample the remote
                        // staging file only for longer copies, with a short deadline.
                        if last_stat.elapsed() >= Duration::from_secs(3) {
                            if let Ok(bytes) =
                                stat.run(Some(Duration::from_secs(3)), || control.check())
                            {
                                if let Ok(size) = file_size(&bytes) {
                                    control
                                        .bytes
                                        .fetch_max(offset + size.min(total), Ordering::Relaxed);
                                }
                            }
                            last_stat = Instant::now();
                        }
                        Ok(())
                    })?;
                    let output = if scp {
                        stat.run(Some(REQUEST_TIMEOUT), || control.check())?
                    } else {
                        output
                    };
                    if file_size(&output)? != total {
                        return Err(Error::SizeMismatch);
                    }
                    control.bytes.store(offset + total, Ordering::Relaxed);
                    if last {
                        control.finalize()?;
                    } else {
                        control.check()?;
                    }
                    link.run(Some(REQUEST_TIMEOUT), || Ok(()))?;
                    Ok(())
                })();
                // A failed put can exit before creating anything. Check the parent
                // only if rm failed, so an absent stage is still a clean cancellation.
                if remove.run(Some(REQUEST_TIMEOUT), || Ok(())).is_err()
                    && !matches!(cleanup_client.list(cleanup_dir), Ok(entries) if !entries.iter().any(|e| e.name() == stage_name))
                {
                    return Err(Error::CleanupFailed);
                }
                result
            }),
        })
    }
}

fn file_size(bytes: &[u8]) -> Result<u64, Error> {
    let text = std::str::from_utf8(bytes).map_err(|_| Error::InvalidListing)?;
    match parse_row(text.trim_end_matches(['\r', '\n']))? {
        (FileKind::File, size, _) => Ok(size),
        _ => Err(Error::NotFile),
    }
}

mod recursive;
pub use recursive::ConflictPolicy;

mod modem;
pub use modem::Modem;
