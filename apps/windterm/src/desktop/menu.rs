use super::*;
use crossterm::{cursor::MoveTo, queue, style::Print};
use std::io::Write;
use windterm_workbench::{SearchHit, search};

use QuickAction::*;

pub(super) const COMMANDS: &[(QuickAction, &str, &str)] = &[
    (Sessions, "Sessions", "会话列表"),
    (Tabs, "Find tab", "查找标签"),
    (Search, "Find", "搜索"),
    (SearchAll, "Find in all tabs", "跨标签搜索"),
    (Outline, "Outline", "大纲"),
    (Fold, "Fold", "折叠"),
    (Pair, "Match pair", "括号配对"),
    (Timestamps, "Time", "时间"),
    (Log, "Log", "日志"),
    (Files, "Files", "文件"),
    (NextTab, "Tab", "标签"),
    (NextPane, "Pane", "窗格"),
    (Split, "Split", "左右分屏"),
    (SplitHorizontal, "Rows", "上下分屏"),
    (CloseTab, "Close", "关闭标签"),
    (CloseRight, "Close tabs to right", "关闭右侧标签"),
    (TabColor, "Tab color", "标签颜色"),
    (Theme, "Theme", "主题"),
    (Language, "Language", "语言"),
    (Focus, "Focus mode", "专注模式"),
    (LocalInput, "Local input", "本地编辑"),
    (Sender, "Send command", "发送命令"),
    (Sync, "Sync input", "同步输入"),
    (Shell, "Shell panel", "Shell 面板"),
    (WebSearch, "Search selection online", "在线检索选区"),
    (Follow, "Live", "实时输出"),
    (Reconnect, "Reconnect", "重新连接"),
    (Lock, "Lock", "锁屏"),
    (Palette, "Commands", "命令面板"),
];

pub(super) fn label(action: QuickAction, zh: bool) -> &'static str {
    COMMANDS
        .iter()
        .find(|item| item.0 == action)
        .map_or("?", |(_, en, cn)| if zh { cn } else { en })
}

pub(super) enum Choice {
    Command(QuickAction),
    Tab(TabId),
    Session(SessionId),
    Theme(String),
    Web(usize),
    Hit(TabId, SearchHit),
}

pub(super) struct Menu {
    pub kind: QuickAction,
    query: String,
    rows: Vec<(String, Choice)>,
    index: usize,
}

impl Menu {
    pub fn new(kind: QuickAction) -> Self {
        Self {
            kind,
            query: String::new(),
            rows: Vec::new(),
            index: 0,
        }
    }

    fn filter(&mut self, desk: &Desktop<'_>) {
        self.rows.clear();
        self.index = 0;
        match self.kind {
            Palette => {
                for &(action, en, zh) in COMMANDS {
                    if action != Palette {
                        let name = if desk.zh {
                            format!("{zh}  {en}")
                        } else {
                            en.into()
                        };
                        self.rows.push((name, Choice::Command(action)));
                    }
                }
            }
            Theme => self.rows.extend(
                desk.config
                    .themes()
                    .map(|(name, _)| (name.into(), Choice::Theme(name.into()))),
            ),
            Sessions => self
                .rows
                .extend(desk.config.sessions().iter().filter_map(|p| {
                    desk.sessions
                        .find(&p.name)
                        .map(|id| (p.name.clone(), Choice::Session(id)))
                })),
            WebSearch => self.rows.extend(
                [
                    "Google",
                    "Bing",
                    "GitHub",
                    "Stack Overflow",
                    "Wikipedia",
                    "DuckDuckGo",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, name)| (name.into(), Choice::Web(i))),
            ),
            SearchAll => {
                if self.query.is_empty() {
                    return;
                }
                for tab in desk.layout.tabs() {
                    let screen = desk
                        .sessions
                        .get(tab.session())
                        .unwrap()
                        .terminal()
                        .unwrap()
                        .screen();
                    for hit in search(screen, &self.query, 512 - self.rows.len()) {
                        let text = screen.line(hit.line).unwrap().text();
                        self.rows.push((
                            format!("{}  {}", tab.title(), text),
                            Choice::Hit(tab.id(), hit),
                        ));
                    }
                }
                return;
            }
            _ => {
                for tab in desk.layout.tabs() {
                    let prefix = if self.kind != Sync {
                        ""
                    } else if desk.sync.contains(&tab.session()) {
                        "[x] "
                    } else {
                        "[ ] "
                    };
                    self.rows
                        .push((format!("{prefix}{}", tab.title()), Choice::Tab(tab.id())));
                }
            }
        }
        let query = self.query.to_lowercase();
        self.rows
            .retain(|(label, _)| label.to_lowercase().contains(&query));
    }

    pub fn draw(&self, out: &mut impl Write, cols: u16, rows: u16, zh: bool) -> io::Result<()> {
        let header = format!("{}   {}_", label(self.kind, zh), self.query);
        queue!(out, MoveTo(0, 1), Print(truncate(&header, cols.into())))?;
        let height = usize::from(rows.saturating_sub(3));
        let first = (self.index + 1).saturating_sub(height);
        for (i, (name, _)) in self.rows.iter().enumerate().skip(first).take(height) {
            let marker = if self.index == i { "> " } else { "  " };
            queue!(
                out,
                MoveTo(0, (i - first + 2) as u16),
                Print(marker),
                Print(truncate(name, cols.saturating_sub(2).into()))
            )?;
        }
        let help = if zh {
            "输入筛选  上下选择  回车确认  Esc 返回"
        } else if self.kind == Sync {
            "Enter toggles target  Esc done"
        } else {
            "Type to filter  Up/Down select  Enter confirm  Esc cancel"
        };
        queue!(out, MoveTo(0, rows - 1), Print(truncate(help, cols.into())))
    }
}

impl Desktop<'_> {
    pub(super) fn open_menu(&mut self, action: QuickAction) {
        let mut menu = Menu::new(action);
        menu.filter(self);
        self.menu = Some(menu);
    }

    pub(super) fn menu_key(&mut self, key: KeyEvent) -> Result<(), Box<dyn Error>> {
        let mut menu = self.menu.take().unwrap();
        match key.code {
            KeyCode::Esc => return Ok(()),
            KeyCode::Up => menu.index = menu.index.saturating_sub(1),
            KeyCode::Down => menu.index = (menu.index + 1).min(menu.rows.len().saturating_sub(1)),
            KeyCode::Backspace => {
                menu.query.pop();
                menu.filter(self);
            }
            KeyCode::Char(ch) if !ch.is_control() && menu.query.len() < 512 => {
                menu.query.push(ch);
                menu.filter(self);
            }
            KeyCode::Enter if !menu.rows.is_empty() => {
                let (_, choice) = menu.rows.swap_remove(menu.index);
                match choice {
                    Choice::Command(action) => self.action(action)?,
                    Choice::Theme(name) => self.theme = name,
                    Choice::Web(index) => self.search_online(index),
                    Choice::Tab(tab) if menu.kind == Sync => {
                        let id = self.session(tab);
                        if !self.sync.remove(&id) {
                            self.sync.insert(id);
                        }
                        let index = menu.index;
                        menu.filter(self);
                        menu.index = index.min(menu.rows.len().saturating_sub(1));
                        self.menu = Some(menu);
                    }
                    Choice::Session(id) => self.activate_session(id)?,
                    Choice::Tab(tab) => {
                        self.layout.activate_tab(tab)?;
                        if menu.kind == Sender {
                            let view = self.views.get_mut(&self.session(tab)).unwrap();
                            view.editor = Some(Editor::default());
                            view.sender = true;
                        }
                    }
                    Choice::Hit(tab, hit) => {
                        self.layout.activate_tab(tab)?;
                        let id = self.session(tab);
                        let screen = self.sessions.get(id)?.terminal().unwrap().screen();
                        self.views
                            .get_mut(&id)
                            .unwrap()
                            .content
                            .jump_hit(screen, &menu.query, hit);
                    }
                }
                self.resize()?;
                self.save();
                return Ok(());
            }
            _ => {}
        }
        self.menu = Some(menu);
        Ok(())
    }
}
