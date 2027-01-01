use windterm_terminal::{
    CellWidth, Color, Cursor, Modes, MouseTracking, Rgb, Row, Style, Terminal, TerminalOptions,
};

fn terminal(columns: usize, rows: usize) -> Terminal {
    Terminal::new(TerminalOptions::new(columns, rows, 2).unwrap())
}

fn lines(term: &Terminal) -> Vec<String> {
    term.screen().rows().iter().map(Row::text).collect()
}

fn assert_valid(term: &Terminal) {
    let screen = term.screen();
    let size = term.options();
    assert_eq!(screen.rows().len(), size.rows());
    assert!(screen.cursor().row < size.rows());
    assert!(screen.cursor().column < size.columns());
    assert!(screen.history().len() <= size.scrollback());
    if term.is_alternate() {
        assert!(screen.history().is_empty());
    }
    for row in screen.rows().iter().chain(screen.history()) {
        let cells = row.cells();
        assert_eq!(cells.len(), size.columns());
        for (i, cell) in cells.iter().enumerate() {
            match cell.width {
                CellWidth::Single => assert!(!cell.text().is_empty()),
                CellWidth::Wide => {
                    assert_eq!(cells[i + 1].width, CellWidth::Continuation);
                    assert_eq!(cells[i + 1].style, cell.style);
                }
                CellWidth::Continuation => {
                    assert_eq!(cells[i - 1].width, CellWidth::Wide);
                    assert_eq!(cell.text(), "");
                }
            }
            assert!(cell.text().len() <= 128);
        }
    }
}

#[test]
fn every_byte_boundary_preserves_parser_state() {
    let stream = "\x1b]2;示例;VT\x1b\\\x1b[1;34mhello\r\n📺界e\u{301}👩‍💻\x1b[0m!";
    let mut baseline = terminal(24, 2);
    baseline.feed(stream.as_bytes());
    assert_eq!(baseline.title(), "示例;VT");
    assert_eq!(lines(&baseline), ["hello", "📺界e\u{301}👩‍💻!"]);
    assert_eq!(baseline.screen().cursor(), Cursor { row: 1, column: 8 });
    for split in 0..=stream.len() {
        let mut term = terminal(24, 2);
        let (a, b) = stream.as_bytes().split_at(split);
        term.feed(a);
        term.feed(b);
        assert_eq!(
            baseline.screen().rows(),
            term.screen().rows(),
            "split {split}"
        );
        assert_eq!(baseline.title(), term.title());
        assert_eq!(baseline.screen().cursor(), term.screen().cursor());
        assert_valid(&term);
    }
}

#[test]
fn combining_marks_and_variation_selectors_at_right_margin() {
    let mut t = terminal(4, 2);
    for byte in "abc❤\u{fe0f}e\u{301}!".as_bytes() {
        t.feed(&[*byte]);
    }
    assert_eq!(lines(&t), ["abc", "❤️e\u{301}!"]);
    assert_eq!(t.screen().rows()[1].cells()[0].width, CellWidth::Wide);
    t.feed("\u{301}".as_bytes());
    assert_eq!(lines(&t)[1], "❤️e\u{301}!\u{301}");
    assert_valid(&t);
}

#[test]
fn delayed_wrap_carriage_return_backspace_and_no_wrap() {
    let mut t = terminal(4, 2);
    t.feed(b"abcd");
    assert_eq!(t.screen().cursor(), Cursor { row: 0, column: 3 });
    t.feed(b"\rZ\x08Y\x1b[4GX\x1b[31mQ");
    assert_eq!(lines(&t), ["YbcX", "Q"]);
    t.feed(b"\x1b[?7l\r123456");
    assert_eq!(lines(&t), ["YbcX", "1236"]);
    assert!(t.screen().history().is_empty());
    assert!(!t.modes().auto_wrap);
}

#[test]
fn basic_and_extended_sgr_colors_and_resets() {
    let mut t = terminal(10, 1);
    t.feed(b"\x1b[1;2;3;4;5;7;8;9;91;44mA\x1b[22;23;24;25;27;28;29;39;49mB");
    t.feed(b"\x1b[38;5;211;48;2;1;2;3mC\x1b[38:2::5:6:7;48:5:231mD");
    t.feed(b"\x1b[38;2;900;1;2mE\x1b[mF");
    let row = t.screen().rows()[0].cells();
    let a = row[0].style;
    assert!(a.bold && a.dim && a.italic && a.underline && a.blink);
    assert!(a.hidden && a.inverse && a.strikethrough);
    assert_eq!(a.foreground, Color::Indexed(9));
    assert_eq!(a.background, Color::Indexed(4));
    assert_eq!(row[1].style, Style::default());
    assert_eq!(row[2].style.foreground, Color::Indexed(211));
    assert_eq!(row[2].style.background, Color::Rgb(Rgb(1, 2, 3)));
    assert_eq!(row[3].style.foreground, Color::Rgb(Rgb(5, 6, 7)));
    assert_eq!(row[3].style.background, Color::Indexed(231));
    assert_eq!(row[4].style, row[3].style);
    assert_eq!(row[5].style, Style::default());
}

#[test]
fn edits_preserve_both_halves_of_wide_glyphs() {
    let mut t = terminal(8, 2);
    t.feed("a中b界c".as_bytes());
    t.feed(b"\x1b[3GZ");
    assert_eq!(lines(&t)[0], "a Zb界c");
    t.feed(b"\x1b[2G\x1b[2@");
    assert_eq!(lines(&t)[0], "a   Zb界");
    t.feed(b"\x1b[2P");
    assert_eq!(lines(&t)[0], "a Zb界");
    t.feed(b"\x1b[6G\x1b[45m\x1b[X");
    assert_eq!(lines(&t)[0], "a Zb");
    assert_eq!(
        t.screen().rows()[0].cells()[4].style.background,
        Color::Indexed(5)
    );
    t.feed(b"\x1b[3G\x1b[4h.\x1b[4l");
    assert_eq!(lines(&t)[0], "a .Zb");
    assert_valid(&t);
}

#[test]
fn cursor_motion_tabs_saving_and_erasure() {
    let mut t = terminal(12, 3);
    t.feed(b"ab\tcd\x1b[2;2H\x1b[32m\x1b7CD\x1b[3;1Hef\x1b[0m\x1b8X");
    assert_eq!(lines(&t), ["ab      cd", " XD", "ef"]);
    assert_eq!(t.screen().style().foreground, Color::Indexed(2));
    t.feed(b"\x1b[1K\x1b[B\x1b[1D\x1b[J");
    assert_eq!(lines(&t), ["ab      cd", "", "e"]);
    t.feed(b"\x1b[2J\x1b[H\x1b[3g\x1b[4G\x1bH\r\tT\x1b[Z!");
    assert_eq!(lines(&t)[0], "   !");
    t.feed(b"\x1b[999;999H!\x1b[s\x1b[H\x1b[u");
    assert_eq!(t.screen().cursor(), Cursor { row: 2, column: 11 });
}

#[test]
fn limited_scrollback_and_clear_history_are_independent_of_viewport() {
    let mut t = terminal(5, 2);
    t.feed(b"a\r\nb\r\nc\r\nd\r\ne");
    assert_eq!(lines(&t), ["d", "e"]);
    assert_eq!(
        t.screen()
            .history()
            .iter()
            .map(Row::text)
            .collect::<Vec<_>>(),
        ["b", "c"]
    );
    t.feed(b"\x1b[3J");
    assert!(t.screen().history().is_empty());
    assert_eq!(lines(&t), ["d", "e"]);
}

#[test]
fn origin_and_margins_scroll_only_the_selected_region() {
    let mut t = terminal(6, 4);
    t.feed(b"top\r\nA\r\nB\r\nend\x1b[2;3r\x1b[?6h\x1b[99;1H\nC");
    assert_eq!(lines(&t), ["top", "B", "C", "end"]);
    t.feed(b"\x1b[H\x1bMD");
    assert_eq!(lines(&t), ["top", "D", "B", "end"]);
    t.feed(b"\x1b[M");
    assert_eq!(lines(&t), ["top", "B", "", "end"]);
    t.feed(b"\x1b[L");
    assert_eq!(lines(&t), ["top", "", "B", "end"]);
    assert!(t.screen().history().is_empty());
    t.feed(b"\x1b[?6l\x1b[r");
    assert_eq!(t.screen().cursor(), Cursor::default());
}

#[test]
fn alternate_screen_and_resize_keep_primary_and_history_isolated() {
    let mut t = terminal(6, 2);
    t.feed("old\r\nma界\r\nX".as_bytes());
    t.feed(b"\x1b[?1049h\x1b[?1049h1\r\n2\r\n3");
    assert!(t.is_alternate());
    assert_eq!(lines(&t), ["2", "3"]);
    assert_valid(&t);
    assert!(t.resize(0, 5).is_err());
    assert_eq!(lines(&t), ["2", "3"]);
    t.resize(3, 3).unwrap();
    t.feed(b"\x1b[?1049lZ");
    assert!(!t.is_alternate());
    assert_eq!(lines(&t), ["ma", "XZ", ""]);
    assert_eq!(t.screen().history()[0].text(), "old");
    assert_valid(&t);
    t.resize(3, 1).unwrap();
    assert_eq!(lines(&t), ["XZ"]);
    assert_eq!(t.screen().history()[1].text(), "ma");
    assert_valid(&t);
}

#[test]
fn modes_title_and_parser_can_be_reset() {
    let mut t = terminal(8, 2);
    t.feed(b"\x1b]0;title\x07\x1b[?25l\x1b[?1;1002;1006;2004h\x1b[20hA\nB");
    assert_eq!(lines(&t), ["A", "B"]);
    assert_eq!(t.title(), "title");
    let m = t.modes();
    assert!(!m.cursor_visible);
    assert!(m.application_cursor && m.bracketed_paste && m.sgr_mouse);
    assert_eq!(m.mouse, MouseTracking::Drag);
    t.feed(b"\x1b[?1049h\x1bc");
    assert_eq!(t.modes(), Modes::default());
    assert!(!t.is_alternate());
    assert_eq!(t.title(), "");
    assert_eq!(lines(&t), ["", ""]);
    t.feed(b"\x1b[31");
    t.reset();
    t.feed(b"mX");
    assert_eq!(lines(&t)[0], "mX");
}

#[test]
fn abusive_sizes_are_rejected_before_allocation() {
    for (cols, rows, history) in [
        (0, 1, 0),
        (1, 0, 1),
        (1, 1, usize::MAX),
        (usize::MAX, 2, 3),
        (1024, 1024, 0),
        (800, 20, 50_000),
    ] {
        assert!(TerminalOptions::new(cols, rows, history).is_err());
    }
}

#[test]
fn arbitrary_sequences_and_resizes_preserve_grid_invariants() {
    let mut t = terminal(9, 4);
    let chunks: &[&[u8]] = &[
        b"\xff\xfe",
        b"\x1b[9999;9999H",
        b"\x1b[?1049h",
        b"\x1b[?1049l",
        b"\n",
        b"\r",
        b"\x1b[1;3r",
        b"\x1b[?6h",
        b"\x1b[?7l",
        b"\x1b[?7h",
        b"\x1b[?6l",
        b"\x1b[2J",
        b"\x1b[P",
        b"\x1b[2@",
        b"\x1b[Z",
        b"\x1b[999T",
        b"\x1b[999S",
        b"\x1b[s",
        b"\x1b[u",
        b"\x1b[M",
        b"\x1b[L",
        b"\x1b[999X",
        b"\x08",
        b"Q",
        "中".as_bytes(),
        "👩‍💻".as_bytes(),
        "\u{301}".as_bytes(),
        b"abc",
        b"\x1b[",
        b"\x1b]2;\x07",
    ];
    let mut x = 12345_u32;
    for i in 0..5000 {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        if i % 13 == 0 {
            t.resize((x % 11 + 1) as usize, (x % 7 + 1) as usize)
                .unwrap();
        }
        t.feed(chunks[(x >> 16) as usize % chunks.len()]);
        assert_valid(&t);
    }
}

#[test]
fn widening_at_the_margin_resumes_after_the_last_character() {
    let mut t = terminal(4, 2);
    t.feed(b"abcd\x1b7");
    t.resize(8, 2).unwrap();
    t.feed(b"e\r\x1b8E");
    assert_eq!(lines(&t), ["abcdE", ""]);
    t.feed(b"fgh");
    t.resize(8, 3).unwrap();
    t.feed(b"i");
    assert_eq!(lines(&t), ["abcdEfgh", "i", ""]);
}

#[test]
fn graphemes_keep_their_cell_when_wrap_is_disabled_or_insert_is_active() {
    let mut t = terminal(4, 2);
    t.feed("\x1b[?7labce\u{301}".as_bytes());
    assert_eq!(lines(&t)[0], "abce\u{301}");
    t.feed("\x1b[2;1Hab\r\x1b[4h❤️".as_bytes());
    assert_eq!(lines(&t)[1], "❤️ab");
    assert_valid(&t);
}

#[test]
fn plain_text_preserves_spacing_without_revealing_concealed_cells() {
    let mut t = terminal(10, 1);
    t.feed("a\x1b[8mb中\x1b[28mc".as_bytes());
    assert_eq!(lines(&t), ["a   c"]);
}

#[test]
fn repaint_range_tracks_edits_cursor_motion_scrolling_and_buffer_changes() {
    use windterm_terminal::CursorShape;
    let mut t = terminal(10, 5);
    assert_eq!(t.take_dirty_rows(), Some(0..5));
    assert_eq!(t.take_dirty_rows(), None);
    t.feed(b"\x1b[32m\x1b]2;title\x07");
    assert_eq!(t.take_dirty_rows(), None);
    t.feed(b"\x1b[3;2H");
    assert_eq!(t.take_dirty_rows(), Some(0..3));
    t.feed(b"\x1b[6 q");
    assert_eq!(t.modes().cursor_shape, CursorShape::Bar);
    assert!(!t.modes().cursor_blink);
    assert_eq!(t.take_dirty_rows(), Some(2..3));
    t.feed(b"\x1b[3 q");
    assert_eq!(t.modes().cursor_shape, CursorShape::Underline);
    assert!(t.modes().cursor_blink);
    t.feed(b"abc\x1b[1D\x1b[1P");
    assert_eq!(t.take_dirty_rows(), Some(2..3));
    t.feed(b"\x1b[2;4r\x1b[4;1H");
    t.take_dirty_rows();
    t.feed(b"\n");
    assert_eq!(t.take_dirty_rows(), Some(1..4));
    t.feed(b"\x1b[?1049h");
    assert_eq!(t.take_dirty_rows(), Some(0..5));
    t.feed(b"\x1b[?1049l");
    assert_eq!(t.take_dirty_rows(), Some(0..5));
    t.resize(4, 2).unwrap();
    assert_eq!(t.take_dirty_rows(), Some(0..2));
    t.feed(b"\x1b[?25l");
    assert_eq!(t.take_dirty_rows(), Some(1..2));
}

#[test]
fn long_control_strings_and_combining_runs_are_bounded_and_parser_recovers() {
    let mut t = terminal(8, 2);
    t.feed(b"\x1b]2;");
    t.feed(&vec![b'x'; 32_768]);
    t.feed(b"\x07A");
    assert!(t.title().len() <= 256);
    t.feed("\u{301}".repeat(2000).as_bytes());
    t.feed(b"B\x1b]999;ignore\x07C\x1bPqignore\x1b\\D");
    let cells = t.screen().rows()[0].cells();
    assert!(cells[0].text().starts_with('A'));
    assert_eq!(cells[1].text(), "B");
    assert_eq!(cells[2].text(), "C");
    assert_eq!(cells[3].text(), "D");
    assert_valid(&t);
}

#[test]
fn dec_line_drawing_g0_g1_and_shift_controls() {
    let mut t = terminal(10, 3);
    for byte in b"\x1b(0lqqk\x1b(B\r\n\x1b)0\x0ex\x0fhi\x0ex\r\nmqqj\x0fq" {
        t.feed(&[*byte]);
    }
    assert_eq!(lines(&t), ["┌──┐", "│hi│", "└──┘q"]);
    t.feed(b"\x0e\x1bcq");
    assert_eq!(lines(&t)[0], "q");
}

#[test]
fn recycled_rows_reset_width_and_attributes_but_keep_erase_background() {
    let mut t = terminal(5, 2);
    t.feed("\x1b[1;31m中cd\r\n1234\r\n2345\r\n\x1b[0;44m3456\r\n".as_bytes());
    assert_eq!(lines(&t), ["3456", ""]);
    assert_eq!(t.screen().history()[0].text(), "1234");
    for cell in t.screen().rows()[1].cells() {
        assert_eq!(cell.width, CellWidth::Single);
        assert_eq!(
            cell.style,
            Style {
                background: Color::Indexed(4),
                ..Style::default()
            }
        );
    }
    assert_valid(&t);
}

#[test]
fn model_replies_survive_resize_reset_and_arbitrary_splits() {
    use windterm_terminal::TerminalType;
    for (model, attributes) in [
        ("vt100", "?1;2"),
        ("vt220", "?62;6"),
        ("vt340", "?63;6"),
        ("vt420", "?64;6"),
        ("vt520", "?65;6"),
        ("xterm", "?1;2"),
        ("xterm-256-colors", "?1;2"),
        ("custom-term", "?1;2"),
    ] {
        let kind = TerminalType::new(model).unwrap();
        let mut t = Terminal::new(TerminalOptions::default().with_type(kind));
        t.resize(22, 4).unwrap();
        t.reset();
        for b in b"\x1b[c\x1b[2;4H\x1b[6n\x1b[5n" {
            t.feed(&[*b]);
        }
        assert_eq!(
            t.take_replies(),
            format!("\x1b[{attributes}c\x1b[2;4R\x1b[0n").as_bytes()
        );
        assert!(t.take_replies().is_empty());
        t.feed(b"\x1b[31m");
        assert_eq!(
            t.screen().style().foreground == Color::Default,
            matches!(model, "vt100" | "vt220" | "vt420")
        );
        t.feed(b"\x1b#8");
        assert!(
            t.screen()
                .rows()
                .iter()
                .all(|row| row.text() == "E".repeat(22))
        );
    }
    let mut t = Terminal::default();
    t.feed(&b"\x1b[6n".repeat(10000));
    assert!(t.take_replies().len() <= 4096);
}

#[test]
fn conformance_query_waits_for_the_terminator_and_ignores_cancelled_requests() {
    use windterm_terminal::TerminalType;
    let query = b"\x1bP$q\"p\x1b\\";
    for (name, level) in [("vt420", 64), ("vt520", 65)] {
        let kind = TerminalType::new(name).unwrap();
        let mut t = Terminal::new(TerminalOptions::default().with_type(kind));
        for &byte in &query[..query.len() - 1] {
            t.feed(&[byte]);
            assert!(t.take_replies().is_empty());
        }
        t.feed(b"\\");
        assert_eq!(
            t.take_replies(),
            format!("\x1bP1$r{level};1\"p\x1b\\").as_bytes()
        );
        t.feed(b"\x1bP$q\"p\x18\x1b\\\x1bP$q\"px\x1b\\\x1bP1$q\"p\x1b\\");
        assert!(t.take_replies().is_empty());
        assert_eq!(t.screen().cursor(), Cursor::default());
    }
    let mut t = Terminal::default();
    t.feed(query);
    assert!(t.take_replies().is_empty());
}

#[test]
fn packed_history_keeps_styles_graphemes_concealment_and_times() {
    let mut t = terminal(64, 2);
    let at = std::time::UNIX_EPOCH;
    t.feed_at(
        "A \x1b[32m界e\u{301}🦀\u{e0b0}\x1b[8mZZ\x1b[0m!".as_bytes(),
        at,
    );
    let expected = t.screen().rows()[0].clone();
    t.feed(b"\r\nsecond\r\nthird");
    let row = &t.screen().history()[0];
    assert!(row.is_compressed());
    assert_eq!(row.timestamp(), Some(at));
    assert_eq!(row.text(), "A 界e\u{301}🦀\u{e0b0}  !");
    assert_eq!(row.cells(), expected.cells());
    t.resize(3, 2).unwrap();
    assert_eq!(t.screen().history()[0].text(), "A");
    assert_valid(&t);
}

#[test]
fn batched_ascii_and_byte_at_a_time_match_after_edits_and_wraps() {
    let stream = "abcdefghi\r\n一二三\x1b[3Gabc\x1b[41m\x1b[K\r\nhello 世界\r\n\x1b[?7l0123456789xyz\x1b[?7h\x1b[2D又x\r\n";
    let mut chunked = terminal(8, 3);
    let mut whole = terminal(8, 3);
    for _ in 0..5 {
        for byte in stream.bytes() {
            chunked.feed(&[byte]);
        }
        whole.feed(stream.as_bytes());
        assert_eq!(whole.screen().rows(), chunked.screen().rows());
        assert_eq!(whole.screen().history(), chunked.screen().history());
        assert_eq!(whole.screen().cursor(), chunked.screen().cursor());
        assert_valid(&whole);
    }
}
