use std::time::{Duration, UNIX_EPOCH};

use windterm_terminal::{Terminal, TerminalOptions};
use windterm_workbench::{TerminalView, matching_pair, outline, search, utc_time};

fn terminal(rows: usize, history: usize) -> Terminal {
    Terminal::new(TerminalOptions::new(32, rows, history).unwrap())
}

#[test]
fn matching_prefers_the_cursor_and_tracks_nested_pairs_across_history() {
    let mut term = terminal(2, 4);
    term.feed("界()「\r\n(inner)\r\nend」".as_bytes());
    let [close, open] = matching_pair(term.screen(), "()「」").unwrap();
    assert_eq!((close.line, close.column), (2, 3));
    assert_eq!((open.line, open.column), (0, 4));

    // The cursor is on ')' and immediately after '('. Prefer the closing one.
    term.feed(b"\x1b[1;1H()\x1b[D");
    let [here, other] = matching_pair(term.screen(), "()").unwrap();
    assert_eq!((here.column, other.column), (1, 0));

    term.feed(b"\r([)]");
    assert!(matching_pair(term.screen(), "()[]").is_none());
}

#[test]
fn timestamps_follow_rows_across_recycling_resize_erase_and_alternate_screens() {
    let mut term = terminal(2, 1);
    let early = UNIX_EPOCH + Duration::from_secs(3600 * 25 + 62);
    let late = early + Duration::from_secs(8);
    term.feed_at(b"ab", early);
    term.feed_at(b"cd\r\nsecond\r\nthird", late);
    assert_eq!(utc_time(early), "01:01:02");
    assert_eq!(term.screen().line(0).unwrap().timestamp(), Some(early));
    term.resize(31, 2).unwrap();
    term.feed_at(b"\r\nfourth", late);
    assert_eq!(term.screen().line_range(), 1..4);
    assert_eq!(term.screen().line(3).unwrap().timestamp(), Some(late));
    term.feed_at(b"\x1b[?1049hother", early);
    assert_eq!(term.screen().line(0).unwrap().timestamp(), Some(early));
    term.feed_at(b"\x1b[?1049l\x1b[3J", late);
    assert_eq!(term.screen().line_range(), 2..4);
    term.feed(b"\x1b[2K");
    assert_eq!(term.screen().line(3).unwrap().timestamp(), None);
}

#[test]
fn find_scans_visible_text_in_history_and_screen_and_reveals_a_folded_match() {
    let mut term = terminal(3, 8);
    term.feed("first\r\n界e\u{301}hit hit\r\ntail\r\n\r\n$ next\r\n\x1b[8mhit\x1b[0mok".as_bytes());
    let screen = term.screen();
    let hits = search(screen, "hit", 20);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].line, 1);
    assert_eq!(hits[0].column, 3);
    assert_eq!(hits[1].column, 7);
    assert!(search(screen, "", 10).is_empty());
    assert_eq!(search(screen, "hit", 1).len(), 1);
    assert_eq!(outline(screen), [0..3, 4..6]);
    let mut view = TerminalView::default();
    view.toggle_fold(0..3);
    assert_eq!(view.visible(screen, 3), [0, 3, 4]);
    assert_eq!(view.folded_lines(0), 2);
    assert!(view.jump_hit(screen, "hit", hits[1].clone()));
    assert_eq!(view.folded_lines(0), 0);
    assert_eq!(view.visible(screen, 3), [1, 2, 3]);
    assert_eq!(view.highlight(), Some(&hits[1]));
    view.follow();
    assert_eq!(view.visible(screen, 3), [3, 4, 5]);
    assert!(view.highlight().is_none());
    assert!(screen.line(1).unwrap().text().contains("hit"));
}

#[test]
fn scroll_anchors_are_independent_and_expired_matches_do_not_jump_to_other_rows() {
    let mut term = terminal(2, 3);
    term.feed(b"one\r\ntwo\r\nthree\r\nfour\r\nfive");
    let hit = search(term.screen(), "one", 1).pop().unwrap();
    let mut paused = TerminalView::default();
    let mut live = TerminalView::default();
    paused.scroll(term.screen(), -2, 2);
    term.feed(b"\r\nsix");
    assert_eq!(paused.visible(term.screen(), 2), [1, 2]);
    assert_eq!(live.visible(term.screen(), 2), [4, 5]);
    assert!(!paused.jump_hit(term.screen(), "one", hit));
    term.feed(b"\r\nseven");
    assert_eq!(paused.visible(term.screen(), 2), [2, 3]);
    paused.scroll(term.screen(), isize::MAX, 2);
    assert!(paused.following());
    paused.toggle_fold(3..6);
    assert_eq!(paused.visible(term.screen(), 2), [3, 6]);
    paused.toggle_fold(3..6);
    assert_eq!(paused.visible(term.screen(), 2), [3, 4]);
    assert!(paused.visible(term.screen(), 0).is_empty());
}
