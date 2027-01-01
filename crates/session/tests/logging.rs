use std::{fs, path::Path};

use tempfile::tempdir;
use windterm_session::{LogLimits, Protocol, SessionManager, SessionState};

fn segments(dir: &Path) -> Vec<String> {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| fs::read_to_string(path).unwrap())
        .collect()
}

#[test]
fn records_visible_output_only_between_start_and_stop_across_chunks() {
    let root = tempdir().unwrap();
    let mut sessions = SessionManager::default();
    let id = sessions.create("one", Protocol::Shell).unwrap();
    let other = sessions.create("two", Protocol::Tcp).unwrap();
    let limits = LogLimits::new(128, 3).unwrap();
    assert!(sessions.start_logging(id, root.path(), limits).is_err());
    sessions.start(id).unwrap();
    sessions.start(other).unwrap();
    sessions.feed(id, b"before").unwrap();
    let dir = sessions.start_logging(id, root.path(), limits).unwrap();
    assert!(sessions.start_logging(id, root.path(), limits).unwrap() == dir);
    for &byte in "\x1b[32mhi界\x1b[0m\x1b]2;omit\x07\x1b[8mX\x1b[0m\r\nA\x1bcB".as_bytes() {
        sessions.feed(id, &[byte]).unwrap();
    }
    sessions.feed(other, b"separate").unwrap();
    sessions.stop_logging(id).unwrap();
    sessions.feed(id, b"after").unwrap();
    assert!(segments(&dir) == ["hi界\nAB"]);
    assert!(!sessions.get(id).unwrap().is_logging());
    assert!(!sessions.get(other).unwrap().is_logging());
}

#[test]
fn rotations_bound_bytes_and_retention_without_splitting_utf8_or_reusing_paths() {
    let root = tempdir().unwrap();
    let mut sessions = SessionManager::default();
    let id = sessions.create("one", Protocol::Shell).unwrap();
    sessions.start(id).unwrap();
    let limits = LogLimits::new(5, 2).unwrap();
    let dir = sessions.start_logging(id, root.path(), limits).unwrap();
    sessions.feed(id, "abc界12xyz34".as_bytes()).unwrap();
    assert!(segments(&dir) == ["界12", "xyz34"]);
    sessions.stop(id).unwrap();
    assert!(!sessions.get(id).unwrap().is_logging());
    sessions.start(id).unwrap();
    assert!(!sessions.get(id).unwrap().is_logging());
    let next = sessions.start_logging(id, root.path(), limits).unwrap();
    assert!(next != dir);
    sessions.feed(id, b"again").unwrap();
    assert!(segments(&next) == ["again"]);
    assert!(segments(&dir) == ["界12", "xyz34"]);
}

#[test]
fn failed_rotation_disables_only_the_log_and_preserves_existing_files() {
    let root = tempdir().unwrap();
    let mut sessions = SessionManager::default();
    let id = sessions.create("one", Protocol::Shell).unwrap();
    sessions.start(id).unwrap();
    let dir = sessions
        .start_logging(id, root.path(), LogLimits::new(4, 1).unwrap())
        .unwrap();
    fs::write(dir.join("00000002.log"), "existing").unwrap();
    sessions.feed(id, b"abcde").unwrap();
    let session = sessions.get(id).unwrap();
    assert!(session.log_failed());
    assert!(!session.is_logging());
    assert_eq!(session.state(), SessionState::Running);
    assert!(session.terminal().unwrap().screen().rows()[0].text() == "abcde");
    assert!(segments(&dir) == ["abcd", "existing"]);
}
