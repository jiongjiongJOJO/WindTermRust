use std::fs;

use tempfile::tempdir;
use windterm_session::{Protocol, SessionManager};
use windterm_workbench::{Direction, WorkbenchLayout};

fn startup(names: &[&str]) -> (SessionManager, WorkbenchLayout) {
    let mut sessions = SessionManager::default();
    let mut layout = WorkbenchLayout::default();
    for name in names {
        let id = sessions.create(name, Protocol::Shell).unwrap();
        layout.open_tab(id, *name).unwrap();
    }
    (sessions, layout)
}

#[test]
fn restore_keeps_tab_labels_independent_of_profile_order_and_omits_screen_text() {
    let temp = tempdir().unwrap();
    let file = temp.path().join("state.toml");
    let (mut sessions, defaults) = startup(&["a", "b"]);
    let id = sessions.find("b").unwrap();
    sessions.start(id).unwrap();
    sessions.feed(id, b"output-marker").unwrap();
    let mut layout = WorkbenchLayout::default();
    layout.open_tab(id, "Build").unwrap();
    layout.save(&file, &defaults, &sessions).unwrap();
    assert!(!fs::read_to_string(&file).unwrap().contains("output-marker"));
    let (sessions, defaults) = startup(&["b", "a"]);
    let loaded = WorkbenchLayout::load(&file, &defaults, &sessions)
        .unwrap()
        .unwrap();
    let current = loaded.tab(loaded.active_tab().unwrap()).unwrap();
    assert_eq!(current.title(), "Build");
    assert_eq!(current.session(), sessions.find("b").unwrap());
}

#[test]
fn restore_resolves_by_name_and_preserves_nested_geometry_focus_color_and_closed_tabs() {
    let temp = tempdir().unwrap();
    let file = temp.path().join("layout/state.toml");
    let (sessions, mut layout) = startup(&["a", "b", "c", "d"]);
    let original = layout.clone();
    let tabs: Vec<_> = layout.tabs().map(|t| t.id()).collect();
    layout.close_tab(tabs[2]).unwrap();
    layout.split_active(Direction::Vertical, tabs[1]).unwrap();
    layout.activate_tab(tabs[3]).unwrap();
    layout.split_active(Direction::Horizontal, tabs[0]).unwrap();
    layout.set_tab_color(tabs[0], Some([3, 10, 150])).unwrap();
    let splits = layout.splits();
    assert_ne!(splits[0].0, splits[1].0);
    layout.set_split_ratio(splits[0].0, 70).unwrap();
    layout.adjust_active_split(-20);
    layout.save(&file, &original, &sessions).unwrap();
    layout.save(&file, &original, &sessions).unwrap();
    let (sessions, defaults) = startup(&["d", "c", "a", "b"]);
    let mut restored = WorkbenchLayout::load(&file, &defaults, &sessions)
        .unwrap()
        .unwrap();
    assert_eq!(
        restored.tabs().map(|t| t.title()).collect::<Vec<_>>(),
        ["a", "b", "d"]
    );
    let active = restored.active_tab().unwrap();
    assert_eq!(
        restored.tab(active).unwrap().session(),
        sessions.find("a").unwrap()
    );
    assert_eq!(restored.tab(active).unwrap().color(), Some([3, 10, 150]));
    let areas = restored.areas(100, 40);
    assert_eq!(areas.len(), 3);
    assert_eq!((areas[0].width, areas[0].height), (70, 12));
    assert_eq!((areas[1].y, areas[1].height), (12, 28));
    assert_eq!((areas[2].x, areas[2].width), (70, 30));
    assert_eq!(restored.areas(10, 1)[0].tab, active);
    restored.close_tab(active).unwrap();
    assert_eq!(restored.panes().len(), 2);
    assert_eq!(restored.splits().len(), 1);
    assert!(
        restored
            .panes()
            .iter()
            .any(|&(p, t)| Some(p) == restored.active_pane() && Some(t) == restored.active_tab())
    );
}

#[test]
fn incomplete_invalid_oversized_and_unavailable_layouts_do_not_mutate_startup() {
    let temp = tempdir().unwrap();
    let file = temp.path().join("state.toml");
    let (sessions, layout) = startup(&["a", "b"]);
    assert!(
        WorkbenchLayout::load(&file, &layout, &sessions)
            .unwrap()
            .is_none()
    );
    for text in [
        "version = ",
        "version=1\nstartup=['a','b']\nactive=0\ntabs=[{profile='a'}]\npanes=[{kind='tab',index=1}]",
        "version=1\nstartup=['a','b']\nactive=0\ntabs=[{profile='a'},{profile='b'}]\npanes=[{kind='tab',index=1}]",
        "version=1\nstartup=['a','b']\nactive=0\ntabs=[{profile='a'},{profile='b'}]\npanes=[{kind='split',vertical=true,ratio=50},{kind='tab',index=0},{kind='tab',index=0}]",
        "version=1\nstartup=['a','b']\nactive=0\ntabs=[{profile='a'}]\npanes=[{kind='split',vertical=true,ratio=50}]",
        &" ".repeat(512 * 1024 + 1),
    ] {
        fs::write(&file, text).unwrap();
        assert!(WorkbenchLayout::load(&file, &layout, &sessions).is_err());
    }
    assert_eq!(layout.tabs().len(), 2);
    layout.save(&file, &layout, &sessions).unwrap();
    let (_, subset) = startup(&["a"]);
    assert!(
        WorkbenchLayout::load(&file, &subset, &sessions)
            .unwrap()
            .is_none()
    );
    let (expanded, all) = startup(&["a", "b", "c"]);
    assert!(
        WorkbenchLayout::load(&file, &all, &expanded)
            .unwrap()
            .is_none()
    );
}
