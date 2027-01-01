//! Preflight the complete selection, then publish one verified file at a time.
//! There is no recursive invocation of scp: a link must never turn into a subtree.
use std::{collections::BTreeSet, path::PathBuf};

use super::*;
use TransferDirection::{Download, Upload};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictPolicy {
    #[default]
    Fail,
    Skip,
    KeepBoth,
}

struct Plan {
    entries: Vec<(FileEntry, PathBuf)>,
    total: u64,
    path_bytes: usize,
}

struct Batch {
    browser: LocalFileBrowser,
    client: SftpClient,
    direction: TransferDirection,
}

impl Batch {
    fn collect(
        &self,
        control: &Control,
        plan: &mut Plan,
        src: FileEntry,
        dst: PathBuf,
        depth: usize,
    ) -> Result<(), Error> {
        control.check()?;
        if !listable_name(src.name()) {
            return Err(Error::InvalidPath);
        }
        if self.direction == Upload && fs::symlink_metadata(src.path())?.is_symlink() {
            return Err(Error::NotFile);
        }
        plan.path_bytes += src.path().as_os_str().len() + dst.as_os_str().len();
        if depth > 64 || plan.entries.len() >= 100_000 || plan.path_bytes > 32 * 1024 * 1024 {
            return Err(Error::ListingTooLarge);
        }
        match src.kind() {
            FileKind::File => {
                plan.total = plan
                    .total
                    .checked_add(src.size())
                    .ok_or(Error::SizeMismatch)?;
                plan.entries.push((src, dst));
            }
            FileKind::Directory => {
                let entries = match self.direction {
                    Upload => {
                        let mut local = self.browser.clone();
                        local.change_dir(src.path())?;
                        local.list()?
                    }
                    Download => self.client.list_with(src.path(), || control.check())?,
                };
                plan.entries.push((src, dst.clone()));
                for child in entries {
                    if matches!(child.kind(), FileKind::File | FileKind::Directory) {
                        let target = dst.join(child.name());
                        self.collect(control, plan, child, target, depth + 1)?;
                    }
                }
            }
            _ => return Err(Error::NotFile),
        }
        Ok(())
    }

    fn execute(&self, control: &Control, plan: Plan) -> Result<(), Error> {
        control.total.store(plan.total, Ordering::Relaxed);
        let mut offset = 0;
        let count = plan.entries.len();
        for (index, (src, dst)) in plan.entries.into_iter().enumerate() {
            control.check()?;
            let last = index + 1 == count;
            if src.kind() == FileKind::Directory {
                if last {
                    control.finalize()?;
                }
                match self.direction {
                    Upload => self
                        .client
                        .command(RemoteSftpOperation::MakeDirectory { remote: dst })?
                        .execute()?,
                    Download => {
                        self.browser.create_dir(dst)?;
                    }
                }
            } else {
                match self.direction {
                    Upload => {
                        let job = self
                            .client
                            .prepare_upload(&self.browser, src.path(), &dst)?;
                        if job.total != src.size() {
                            return Err(Error::SizeMismatch);
                        }
                        (job.run)(control, offset, last)?;
                    }
                    Download => {
                        let job = self.client.prepare_download(&self.browser, &src, &dst)?;
                        (job.run)(control, offset, last)?;
                    }
                }
                offset += src.size();
            }
        }
        Ok(())
    }
}

impl SftpClient {
    /// Copy selected entries into the opposite directory. An existing directory
    /// is a conflict at the selection root; never silently merge its children.
    pub fn copy_selection(
        &self,
        browser: &LocalFileBrowser,
        remote_dir: impl AsRef<Path>,
        direction: TransferDirection,
        selection: Vec<FileEntry>,
        policy: ConflictPolicy,
    ) -> Result<TransferTask, Error> {
        if selection.is_empty() {
            return Err(Error::NotFile);
        }
        let dir = remote_dir.as_ref().to_owned();
        let batch = Batch {
            browser: browser.clone(),
            client: self.clone(),
            direction,
        };
        TransferTask::spawn(direction, 0, move |control| {
            let (destination, existing) = match direction {
                Upload => (
                    dir.clone(),
                    batch.client.list_with(&dir, || control.check())?,
                ),
                Download => (batch.browser.current().to_owned(), batch.browser.list()?),
            };
            let mut used: BTreeSet<_> = existing.into_iter().map(|e| e.name().to_owned()).collect();
            let mut plan = Plan {
                entries: Vec::new(),
                total: 0,
                path_bytes: 0,
            };
            for src in selection {
                let mut name = src.name().to_owned();
                if used.contains(&name) {
                    match policy {
                        ConflictPolicy::Fail => return Err(Error::AlreadyExists),
                        ConflictPolicy::Skip => continue,
                        ConflictPolicy::KeepBoth => {
                            name = (1..=used.len() + 1)
                                .map(|n| format!("{} ({n})", src.name()))
                                .find(|candidate| !used.contains(candidate))
                                .unwrap();
                        }
                    }
                }
                batch.collect(control, &mut plan, src, destination.join(&name), 0)?;
                used.insert(name);
            }
            batch.execute(control, plan)
        })
    }
}
