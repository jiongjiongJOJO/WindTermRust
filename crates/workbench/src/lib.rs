//! Desktop-workbench state shared by a renderer and input adapters.
//!
//! This crate deliberately contains no window toolkit.  It owns the state and
//! the commands that a desktop renderer needs, so a native renderer can be
//! added per platform without changing session, layout, or file semantics.

mod content;
mod explorer;
mod files;
mod layout;
mod quick_connect;
mod sftp;
mod transfer;
mod tree;

pub use content::{SearchHit, TerminalView, matching_pair, outline, search, search_url, utc_time};
pub use explorer::{ExplorerAction, ExplorerPanel, ExplorerSide, FileEdit};
pub use files::{FileBrowserError, FileEntry, FileKind, LocalFileBrowser};
pub use layout::groups::{Docks, GroupNode, Groups, Instance, Placement, TabInfo};
pub use layout::{Direction, LayoutError, PaneArea, PaneId, Tab, TabId, WorkbenchLayout};
pub use quick_connect::{QuickConnectError, QuickConnectRequest};
pub use sftp::{RemoteSftpCommand, RemoteSftpOperation, SftpClient, TransferMethod};
pub use transfer::{
    ConflictPolicy, Modem, TransferDirection, TransferProgress, TransferState, TransferTask,
};
pub use tree::{NodeId, SessionTree, TreeError, TreeItem};
