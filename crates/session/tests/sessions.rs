use windterm_session::{Protocol, SessionError, SessionManager, SessionState};
use windterm_terminal::{Color, TerminalOptions};

#[test]
fn only_running_sessions_consume_input_and_restart_clears_state() {
    let mut m = SessionManager::default();
    let id = m.create("local", Protocol::Shell).unwrap();
    assert_eq!(m.get(id).unwrap().state(), SessionState::Idle);
    assert!(m.get(id).unwrap().terminal().is_none());
    assert_eq!(m.feed(id, b"x"), Err(SessionError::NotRunning));
    assert_eq!(m.stop(id), Err(SessionError::NotRunning));
    m.start(id).unwrap();
    assert_eq!(m.start(id), Err(SessionError::AlreadyRunning));
    m.feed(id, b"first\x1b[31").unwrap();
    m.stop(id).unwrap();
    assert_eq!(m.get(id).unwrap().state(), SessionState::Stopped);
    assert_eq!(m.feed(id, b"x"), Err(SessionError::NotRunning));
    assert_eq!(m.stop(id), Err(SessionError::NotRunning));
    assert_eq!(
        m.get(id).unwrap().terminal().unwrap().screen().rows()[0].text(),
        "first"
    );
    m.start(id).unwrap();
    m.feed(id, b"m!").unwrap();
    assert_eq!(
        m.get(id).unwrap().terminal().unwrap().screen().rows()[0].text(),
        "m!"
    );
}

#[test]
fn duplicate_keeps_profile_and_dimensions_but_streams_are_independent() {
    let mut m = SessionManager::new(TerminalOptions::new(20, 5, 0).unwrap());
    let a = m.create("左", Protocol::Serial).unwrap();
    m.start(a).unwrap();
    m.resize(a, 22, 3).unwrap();
    m.feed(a, b"X\x1b[3").unwrap();
    let b = m.duplicate(a, "右").unwrap();
    let copy = m.get(b).unwrap();
    assert_eq!(copy.protocol(), Protocol::Serial);
    assert_eq!(copy.options(), TerminalOptions::new(22, 3, 0).unwrap());
    assert_eq!(copy.state(), SessionState::Idle);
    assert_eq!(m.selected(), Some(a));
    m.start(b).unwrap();
    m.feed(b, b"1mB").unwrap();
    m.feed(a, b"2mA").unwrap();
    let left = m.get(a).unwrap().terminal().unwrap().screen();
    let right = m.get(b).unwrap().terminal().unwrap().screen();
    assert_eq!(left.rows()[0].text(), "XA");
    assert_eq!(left.style().foreground, Color::Indexed(2));
    assert_eq!(right.rows()[0].text(), "1mB");
    assert_eq!(right.style().foreground, Color::Default);
    assert_eq!(m.resize(a, 0, 0), Err(SessionError::InvalidSize));
    assert_eq!(m.get(a).unwrap().options(), m.get(b).unwrap().options());
}

#[test]
fn stable_ids_and_selection_survive_rename_and_close() {
    let mut m = SessionManager::default();
    let a = m.create("A", Protocol::Ssh).unwrap();
    let b = m.create("B", Protocol::Tmux).unwrap();
    let c = m.create("C", Protocol::Tcp).unwrap();
    m.select(b).unwrap();
    m.rename(b, "second").unwrap();
    assert_eq!(m.find("B"), None);
    assert_eq!(m.find("second"), Some(b));
    assert_eq!(m.selected(), Some(b));
    m.close(b).unwrap();
    assert_eq!(m.select(b), Err(SessionError::NotFound));
    assert_eq!(m.selected(), Some(c));
    m.close(c).unwrap();
    assert_eq!(m.selected(), Some(a));
    m.close(a).unwrap();
    assert_eq!(m.selected(), None);
    assert_eq!(m.close(a), Err(SessionError::NotFound));
    assert!(m.create("A", Protocol::Shell).unwrap().get() > c.get());
}

#[test]
fn invalid_names_and_collisions_leave_the_manager_unchanged() {
    let mut m = SessionManager::default();
    for bad in ["", " ", " a", "a ", "a\nb", &"界".repeat(81)] {
        assert_eq!(
            m.create(bad, Protocol::Sftp),
            Err(SessionError::InvalidName)
        );
    }
    let id = m.create("one", Protocol::Shell).unwrap();
    assert_eq!(id.get(), 1);
    m.rename(id, "one").unwrap();
    m.create("two", Protocol::Telnet).unwrap();
    assert_eq!(m.duplicate(id, "two"), Err(SessionError::DuplicateName));
    assert_eq!(m.rename(id, "two"), Err(SessionError::DuplicateName));
    assert_eq!(m.find("one"), Some(id));
    assert_eq!(m.iter().len(), 2);
}

#[test]
fn repaint_events_are_independent_even_when_sessions_are_stopped() {
    let mut m = SessionManager::default();
    let a = m.create("A", Protocol::Shell).unwrap();
    let b = m.create("B", Protocol::Shell).unwrap();
    assert_eq!(m.take_dirty_rows(a), Ok(None));
    m.start(a).unwrap();
    m.start(b).unwrap();
    assert_eq!(m.take_dirty_rows(a), Ok(Some(0..24)));
    m.feed(a, b"A").unwrap();
    m.stop(a).unwrap();
    assert_eq!(m.take_dirty_rows(b), Ok(Some(0..24)));
    assert_eq!(m.take_dirty_rows(a), Ok(Some(0..1)));
    assert_eq!(m.take_dirty_rows(a), Ok(None));
    m.resize(a, 5, 2).unwrap();
    assert_eq!(m.take_dirty_rows(a), Ok(Some(0..2)));
    assert_eq!(m.take_dirty_rows(b), Ok(None));
}
