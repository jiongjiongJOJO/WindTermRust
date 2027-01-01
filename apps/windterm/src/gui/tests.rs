use super::*;
use egui::{Context, Event, ImeEvent, Key, Modifiers, RawInput};
use std::thread;

fn key_event(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn frame(d: &mut Desk, size: [f32; 2], events: Vec<Event>) -> egui::FullOutput {
    let ctx = d.ctx.clone();
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size.into())),
        events,
        ..Default::default()
    };
    d.reserve_tabs(&ctx, &mut input);
    ctx.run(input, |ctx| d.frame(ctx))
}

#[test]
fn tab_traversal_cannot_steal_the_next_shortcut() {
    let mut d = empty();
    for id in 1..=2 {
        d.groups.insert(id, LOCAL.into());
        d.attach(id, SessionProfile::local(), false);
    }
    let size = [1366., 768.];
    frame(&mut d, size, vec![]);
    frame(&mut d, size, vec![key_event(Key::Tab, Modifiers::COMMAND)]);
    assert_eq!(d.active(), Some(1));
    frame(
        &mut d,
        size,
        vec![key_event(Key::P, Modifiers::COMMAND | Modifiers::SHIFT)],
    );
    assert!(matches!(d.dialog, Some(Dialog::Palette(..))));
}

fn empty() -> Desk {
    Desk::new(
        Context::default(),
        Config::from_toml("sessions = []").unwrap(),
        None,
        None,
        None,
    )
}

#[test]
fn native_layout_preserves_splits_and_hidden_docks_at_small_sizes() {
    let mut d = empty();
    for id in 1..=4 {
        d.groups.insert(id, LOCAL.into());
        d.attach(id, SessionProfile::local(), false);
        let sid = d.tabs[&id].sid;
        d.sessions.start(sid).unwrap();
        d.sessions
            .feed(sid, "$ hello\r\n界e\u{301}".as_bytes())
            .unwrap();
    }
    d.groups.relocate(3, 1, Placement::Below);
    d.groups.relocate(2, 1, Placement::Right);
    let initial = d.groups.clone();
    for size in [
        [1366., 768.],
        [460., 310.],
        [1024., 640.],
        [1920., 1080.],
        [1366., 768.],
    ] {
        let output = frame(&mut d, size, vec![]);
        assert!(output.shapes.len() > 25);
        assert_eq!(initial, d.groups);
        for id in d.groups.ids() {
            let screen = d.term(id).unwrap().screen();
            assert!(screen.columns() > 0 && !screen.rows().is_empty());
        }
    }
    let dims = (
        d.term(2).unwrap().screen().columns(),
        d.term(2).unwrap().screen().rows().len(),
    );
    assert!((25..70).contains(&dims.0) && (5..20).contains(&dims.1));
    d.action(Action::CloseRight);
    assert_eq!(d.groups, initial);
    d.groups.merge();
    let right = d
        .groups
        .peers(2)
        .iter()
        .copied()
        .skip_while(|&id| id != 2)
        .skip(1)
        .collect::<Vec<_>>();
    for id in right {
        d.close(id);
    }
    assert_eq!(d.groups.active(), Some(2));
    for id in d.groups.ids().collect::<Vec<_>>() {
        d.close(id);
    }
    frame(&mut d, [1024., 640.], vec![]);
    assert!(d.groups.active().is_none());
}

#[test]
fn restored_layout_does_not_launch_unknown_or_disabled_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layout.toml");
    let mut groups = Groups::default();
    groups.insert(1, "name/unknown".into());
    groups.insert(2, "id/keep".into());
    groups.save(&path).unwrap();
    let cfg = Config::from_toml(
        "[[sessions]]\nid='keep'\nname='renamed'\nprotocol='shell'\nstartup=false",
    )
    .unwrap();
    let d = Desk::new(Context::default(), cfg, None, Some(path.clone()), None);
    assert_eq!(d.tabs.len(), 1);
    assert_eq!(d.tabs[&2].status, Status::Idle);
    assert!(d.tabs[&2].link.is_none());
    drop(d);
    assert_eq!(Groups::load(&path).unwrap(), Some(groups));
}

#[test]
fn v1_import_adds_background_tabs_and_keeps_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let v1 = dir.path().join("layout.toml");
    let v2 = dir.path().join("layout.toml.v2.toml");
    let config = dir.path().join("settings.toml");
    std::fs::write(&config,"[workbench]\nlayout_file='layout.toml'\n[[sessions]]\nname='one'\nprotocol='tcp'\n[[sessions]]\nname='two'\nprotocol='tcp'").unwrap();
    let cfg = Config::load(config).unwrap();
    let sessions = cfg.create_profiles().unwrap();
    let mut old = WorkbenchLayout::default();
    for p in cfg.sessions() {
        old.open_tab(sessions.find(&p.name).unwrap(), &p.name)
            .unwrap();
    }
    old.save(&v1, &old, &sessions).unwrap();
    let data = std::fs::read(&v1).unwrap();
    let d = Desk::new(Context::default(), cfg, None, Some(v2.clone()), None);
    assert_eq!(d.groups.peers(1).len(), 2);
    assert_eq!(d.title(d.groups.active().unwrap()), "two");
    drop(d);
    assert_eq!(std::fs::read(v1).unwrap(), data);
    assert!(Groups::load(&v2).unwrap().is_some());
}

#[test]
fn live_gui_routes_composition_paste_and_modal_input_exactly_once() {
    use std::{io::Read, net::TcpListener};
    let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let cfg = Config::from_toml(&format!(
        "[[sessions]]\nname='test'\nprotocol='tcp'\nconnection={{host='127.0.0.1',port={}}}",
        server.local_addr().unwrap().port()
    ))
    .unwrap();
    let mut d = Desk::new(Context::default(), cfg, None, None, None);
    let (mut peer, _) = server.accept().unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let start = Instant::now();
    while d.tabs[&1].status != Status::Running {
        assert!(start.elapsed() < Duration::from_secs(2));
        d.drain();
        thread::yield_now();
    }
    let size = [1366., 768.];
    frame(&mut d, size, vec![]);
    frame(
        &mut d,
        size,
        vec![
            Event::Ime(ImeEvent::Preedit("ni".into())),
            key_event(Key::Enter, Modifiers::NONE),
        ],
    );
    frame(
        &mut d,
        size,
        vec![
            Event::Ime(ImeEvent::Commit("你".into())),
            Event::Text("你".into()),
        ],
    );
    frame(&mut d, size, vec![Event::Paste("one\ntwo".into())]);
    assert!(matches!(d.dialog, Some(Dialog::Send(..))));
    frame(&mut d, size, vec![Event::Text("ignored".into())]);
    d.dialog = None;
    d.locked = true;
    frame(&mut d, size, vec![Event::Text("hidden".into())]);
    d.locked = false;
    d.ctx.memory_mut(|m| m.stop_text_input());
    d.deliver(&[(1, d.tabs[&1].generation + 1)], "expired", true);
    d.input(1, b"!".to_vec());
    let mut result = [0; 4];
    peer.read_exact(&mut result).unwrap();
    assert_eq!(result, "你!".as_bytes());
}

#[cfg(unix)]
#[test]
fn live_shell_is_resized_keeps_output_and_can_reconnect() {
    let cfg=Config::from_toml("[[sessions]]\nname='test'\nprotocol='shell'\nconnection={program='/bin/sh',args=['-c','read x; echo FINAL-$x; exit 7']}").unwrap();
    let mut d = Desk::new(Context::default(), cfg, None, None, None);
    for i in 0..2 {
        if i == 1 {
            d.connect(1);
        }
        let start = Instant::now();
        while d.tabs[&1].status == Status::Connecting {
            d.drain();
            assert!(start.elapsed() < Duration::from_secs(3));
            thread::yield_now();
        }
        assert_eq!(d.tabs[&1].status, Status::Running);
        frame(
            &mut d,
            [1366., 768.],
            vec![
                Event::Text("ok".into()),
                key_event(Key::Enter, Modifiers::NONE),
            ],
        );
        while d.tabs[&1].status == Status::Running {
            d.drain();
            assert!(start.elapsed() < Duration::from_secs(3));
            thread::yield_now();
        }
        assert_eq!(d.tabs[&1].status, Status::Exited(Some(7)));
        assert!(
            d.term(1)
                .unwrap()
                .screen()
                .rows()
                .iter()
                .any(|r| r.text() == "FINAL-ok")
        );
    }
}

#[test]
fn twenty_instances_four_groups_replay_and_focus_do_not_share_screens() {
    let mut d = empty();
    for id in 1..=20 {
        assert!(d.groups.insert(id, LOCAL.into()));
        d.attach(id, SessionProfile::local(), false);
        let sid = d.tabs[&id].sid;
        d.sessions.start(sid).unwrap();
        let replay = format!("row {id} 界\r\n").repeat(520);
        for chunk in replay.as_bytes().chunks(73) {
            d.sessions.feed(sid, chunk).unwrap();
        }
    }
    for (id, anchor, side) in [
        (20, 1, Placement::Below),
        (19, 1, Placement::Right),
        (18, 20, Placement::Right),
    ] {
        assert!(d.groups.relocate(id, anchor, side));
    }
    for id in 1..=20 {
        d.select(id);
        frame(&mut d, [1920., 1080.], Vec::new());
        assert_eq!(d.active(), Some(id));
        let s = d.term(id).unwrap().screen();
        assert!(
            s.history()
                .iter()
                .all(|r| r.text() == format!("row {id} 界"))
        );
    }
    assert_eq!(d.groups.nodes().len(), 7);
    d.groups.merge();
    d.select(5);
    d.action(Action::CloseRight);
    if let Some(Dialog::Close(ids)) = d.dialog.take() {
        for id in ids {
            d.close(id);
        }
    }
    assert_eq!(d.groups.peers(5), &[1, 2, 3, 4, 5]);
}
