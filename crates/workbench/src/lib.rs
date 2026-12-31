//! Desktop-workbench state shared by a renderer and input adapters.
//!
//! This crate deliberately contains no window toolkit.  It owns the state and
//! the commands that a desktop renderer needs, so a native renderer can be
//! added per platform without changing session, layout, or file semantics.

mod files;
mod layout;
mod quick_connect;
mod tree;

pub use files::{
    FileBrowserError, FileEntry, FileKind, LocalFileBrowser, RemoteSftpCommand,
    RemoteSftpOperation,
};
pub use layout::{Direction, LayoutError, PaneId, Tab, TabId, WorkbenchLayout};
pub use quick_connect::{QuickConnectError, QuickConnectRequest};
pub use tree::{NodeId, SessionTree, TreeError, TreeItem};

