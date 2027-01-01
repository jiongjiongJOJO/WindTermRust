use std::fs;

use tempfile::tempdir;
use windterm_protocol::Endpoint;
use windterm_session::{Protocol, SessionManager};
use windterm_workbench::{
    Direction, FileBrowserError, FileKind, LocalFileBrowser, QuickConnectError,
    QuickConnectRequest, RemoteSftpCommand, RemoteSftpOperation, SessionTree, WorkbenchLayout,
};

#[test]
fn tabs_and_splits_keep_session_state_independent() {
    let mut sessions = SessionManager::default();
    let first = sessions.create("first", Protocol::Shell).unwrap();
    let second = sessions.create("second", Protocol::Ssh).unwrap();
    let mut layout = WorkbenchLayout::default();
    let first_tab = layout.open_tab(first, "first").unwrap();
    let second_tab = layout.open_tab(second, "second").unwrap();
    assert_eq!(layout.active_tab(), Some(second_tab));
    let pane = layout.split_active(Direction::Vertical, first_tab).unwrap();
    assert_eq!(layout.active_pane(), Some(pane));
    assert_eq!(layout.panes().len(), 2);
    let split = layout.splits()[0].0;
    layout.set_split_ratio(split, 80).unwrap();
    assert_eq!(layout.splits()[0].2, 80);
    layout.activate_tab(first_tab).unwrap();
    assert_eq!(layout.active_tab(), Some(first_tab));
    layout.close_tab(first_tab).unwrap();
    assert_eq!(layout.tabs().len(), 1);
}

#[test]
fn session_tree_is_ordered_and_moves_subtrees() {
    let mut sessions = SessionManager::default();
    let one = sessions.create("one", Protocol::Shell).unwrap();
    let two = sessions.create("two", Protocol::Sftp).unwrap();
    let mut tree = SessionTree::from_manager(&sessions);
    let folder = tree.create_folder(tree.root(), "Remote").unwrap();
    let session_node = tree
        .insert_session(folder, two, "two-copy", Protocol::Sftp)
        .unwrap_err();
    assert_eq!(
        session_node,
        windterm_workbench::TreeError::DuplicateSession
    );
    let one_node = tree
        .visible()
        .into_iter()
        .find(|(_, item)| item.session() == Some(one))
        .unwrap()
        .1
        .id();
    tree.move_item(one_node, folder).unwrap();
    assert_eq!(tree.get(one_node).unwrap().parent(), Some(folder));
    let removed = tree.remove(folder).unwrap();
    assert_eq!(removed, vec![one]);
}

#[test]
fn quick_connect_has_no_path_or_credential_surface() {
    let request = QuickConnectRequest::parse("sftp://example.invalid:2222", "remote").unwrap();
    assert_eq!(request.protocol(), Protocol::Sftp);
    assert_eq!(request.host(), "example.invalid");
    assert_eq!(request.port(), Some(2222));
    let mut sessions = SessionManager::default();
    assert!(request.create_session(&mut sessions).is_ok());
    assert_eq!(
        QuickConnectRequest::parse("ssh://example.invalid/relative", "broken"),
        Err(QuickConnectError::CredentialsNotAccepted)
    );
    assert_eq!(
        QuickConnectRequest::parse("tcp://example.invalid", "missing-port"),
        Err(QuickConnectError::InvalidPort)
    );
}

#[test]
fn local_browser_confines_operations_and_keeps_listing_deterministic() {
    let temp = tempdir().unwrap();
    let mut browser = LocalFileBrowser::new(temp.path()).unwrap();
    browser.create_file("b.txt", b"two").unwrap();
    browser.create_dir("dir").unwrap();
    browser.create_file("a.txt", b"one").unwrap();
    let entries = browser.list().unwrap();
    assert_eq!(
        entries.iter().map(|entry| entry.name()).collect::<Vec<_>>(),
        ["a.txt", "b.txt", "dir"]
    );
    assert_eq!(entries[0].kind(), FileKind::File);
    browser.change_dir("dir").unwrap();
    browser.create_file("nested", b"x").unwrap();
    browser.parent().unwrap();
    browser.rename("b.txt", "c.txt").unwrap();
    browser.copy("c.txt", "copy.txt").unwrap();
    browser.delete("c.txt").unwrap();
    assert!(matches!(
        browser.change_dir("../../"),
        Err(FileBrowserError::OutsideRoot)
    ));
    assert_eq!(fs::read(temp.path().join("copy.txt")).unwrap(), b"two");
}

#[cfg(windows)]
#[test]
fn absolute_paths_accept_children_but_reject_sibling_directories() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("root");
    let child = root.join("child");
    let sibling = temp.path().join("root-other");
    fs::create_dir_all(&child).unwrap();
    fs::create_dir(&sibling).unwrap();
    let mut browser = LocalFileBrowser::new(&root).unwrap();
    browser.change_dir(&child).unwrap();
    let file = child.join("data");
    browser.create_file(&file, b"ok").unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"ok");
    assert_eq!(
        browser.change_dir(&sibling),
        Err(FileBrowserError::OutsideRoot)
    );
    assert_eq!(
        browser.change_dir(root.join("..").join("root-other")),
        Err(FileBrowserError::OutsideRoot)
    );
    assert!(matches!(
        browser.create_file(sibling.join("outside"), b"no"),
        Err(FileBrowserError::OutsideRoot)
    ));
    assert!(!sibling.join("outside").exists());
    assert_eq!(browser.current(), child.canonicalize().unwrap());
    browser.delete(&file).unwrap();
    browser.change_dir(&root).unwrap();
    assert_eq!(browser.current(), browser.root());
}

#[test]
fn remote_sftp_command_uses_literal_arguments_and_batch_script() {
    let command = RemoteSftpCommand::build(
        &Endpoint::Sftp {
            host: "example.invalid".into(),
            port: Some(2222),
        },
        RemoteSftpOperation::Rename {
            from: "old name".into(),
            to: "new name".into(),
        },
    )
    .unwrap();
    assert_eq!(command.program(), "sftp");
    assert!(command.args().iter().any(|arg| arg == "-P"));
    assert_eq!(command.script(), b"rename 'old name' 'new name'\n");
    assert_eq!(
        RemoteSftpCommand::build(
            &Endpoint::shell(),
            RemoteSftpOperation::List { remote: "/".into() }
        ),
        Err(FileBrowserError::UnsupportedEndpoint)
    );
}
