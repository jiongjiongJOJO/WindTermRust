use super::*;
use std::sync::mpsc::TryRecvError;
use windterm_protocol::Error as ChannelError;

fn restore(cfg: &Config, path: &Path) -> std::io::Result<Option<Groups>> {
    if let Some(groups) = Groups::load(path)? {
        return Ok(Some(groups));
    }
    let Some(v1) = cfg.layout_file() else {
        return Ok(None);
    };
    let sessions = cfg.create_profiles().map_err(std::io::Error::other)?;
    let mut start = WorkbenchLayout::default();
    for p in cfg.sessions().iter().filter(|p| p.startup) {
        start
            .open_tab(sessions.find(&p.name).unwrap(), &p.name)
            .map_err(std::io::Error::other)?;
    }
    WorkbenchLayout::load(&v1, &start, &sessions)?
        .map(|old| Groups::migrate(&old, &sessions))
        .transpose()
}

impl Desk {
    pub(super) fn new(
        ctx: egui::Context,
        config: Config,
        store: Option<ConfigFile>,
        layout: Option<PathBuf>,
        profile: Option<String>,
    ) -> Self {
        let sessions = SessionManager::new(config.terminal());
        let mut d = Self {
            ctx,
            config,
            store,
            layout,
            groups: Groups::default(),
            tabs: BTreeMap::new(),
            sessions,
            next_id: 0,
            rotate: 0,
            tab_events: Vec::new(),
            retiring: Vec::new(),
            dialog: None,
            filter: String::new(),
            open_filter: String::new(),
            bottom: Bottom::default(),
            shell_focus: false,
            focus: false,
            locked: false,
            hidden_pointer: false,
            sync: BTreeSet::new(),
            broadcast: false,
            sender: String::new(),
            ending: 1,
            sender_all: false,
            note: String::new(),
            dragging: None,
            search: dialogs::Search::default(),
            style: None,
            command_group: String::new(),
        };
        if let Some(path) = &d.layout {
            match restore(&d.config, path) {
                Ok(Some(groups)) => {
                    d.groups = groups;
                    let ids: Vec<_> = d.groups.ids().collect();
                    let options = d.config.terminal();
                    let mut available = 1_048_576 / (options.columns() * options.rows());
                    for id in ids {
                        let key = &d.groups.info(id).unwrap().profile;
                        let profile = if key == LOCAL {
                            Some(SessionProfile::local())
                        } else {
                            d.config
                                .sessions()
                                .iter()
                                .find(|p| {
                                    p.reference() == *key || format!("name/{}", p.name) == *key
                                })
                                .cloned()
                        };
                        if let Some(p) = profile {
                            d.next_id = d.next_id.max(id);
                            // Restoration can only auto-start explicitly enabled profiles.
                            let connect = p.startup && available > 0;
                            if connect {
                                available -= 1;
                            } else if p.startup {
                                d.note = "Startup limit reached · Extra tabs paused".into();
                            }
                            d.attach(id, p, connect);
                        } else {
                            d.groups.close(id);
                            d.note = "Missing profile · Layout preserved".into();
                            d.layout = None;
                        }
                    }
                    return d;
                }
                Err(_) => {
                    d.note = "Invalid layout · Original preserved".into();
                    d.layout = None;
                }
                Ok(None) => {}
            }
        }
        if profile.is_some() || !d.config.workbench().choose_sessions {
            let profiles: Vec<_> = d
                .config
                .sessions()
                .iter()
                .filter(|p| profile.as_ref().map_or(p.startup, |name| &p.name == name))
                .cloned()
                .collect();
            for p in profiles {
                d.open_profile(p);
            }
            if let Some(&id) = d.tabs.keys().next() {
                d.groups.select(id);
            }
        }
        d
    }

    pub(super) fn title(&self, id: Id) -> &str {
        self.groups
            .info(id)
            .and_then(|t| t.title.as_deref())
            .unwrap_or_else(|| {
                self.tabs
                    .get(&id)
                    .map_or("Shell", |t| t.profile.name.as_str())
            })
    }
    pub(super) fn active(&self) -> Option<Id> {
        if self.shell_focus
            && self.bottom == Bottom::Shell
            && self.groups.docks.bottom
            && !self.focus
            && self.tabs.contains_key(&SHELL)
        {
            Some(SHELL)
        } else {
            self.groups.active()
        }
    }
    pub(super) fn select(&mut self, id: Id) {
        if !self.tabs.contains_key(&id) {
            return;
        }
        if let Some(old) = self
            .active()
            .filter(|&old| old != id)
            .and_then(|id| self.tabs.get_mut(&id))
        {
            old.screen.preedit.clear();
        }
        self.shell_focus = id == SHELL;
        if id != SHELL {
            self.groups.select(id)
        }
        self.ctx.memory_mut(|m| m.stop_text_input());
    }
    pub(super) fn local(&mut self) {
        self.open(SessionProfile::local(), LOCAL.into());
    }
    pub(super) fn open_profile(&mut self, p: SessionProfile) {
        let key = p.reference();
        self.open(p, key);
    }
    pub(super) fn open(&mut self, p: SessionProfile, key: String) {
        self.next_id += 1;
        if !self.groups.insert(self.next_id, key) {
            self.note = "Tab limit reached".into();
            return;
        }
        self.attach(self.next_id, p, true);
        self.select(self.next_id);
    }
    pub(super) fn attach(&mut self, id: Id, profile: SessionProfile, connect: bool) {
        let sid = self
            .sessions
            .create(&format!("instance-{id}"), profile.protocol)
            .unwrap();
        let mut view = TerminalView::default();
        view.timestamps = self.config.workbench().timestamps;
        let address = profile.name.clone();
        self.tabs.insert(
            id,
            Tab {
                sid,
                profile,
                link: None,
                status: Status::Idle,
                view,
                screen: Default::default(),
                files: Default::default(),
                local: false,
                line: String::new(),
                focus_line: false,
                completion: None,
                address,
                generation: 0,
            },
        );
        if connect {
            self.connect(id);
        }
    }
    pub(super) fn disconnect(&mut self, id: Id) {
        if let Some(t) = self.tabs.get_mut(&id) {
            if let Some(link) = t.link.take() {
                self.retiring.push(link.retire());
            }
            t.generation += 1;
            t.files.cancel_remote();
            t.status = Status::Idle;
            let _ = self.sessions.stop(t.sid);
            self.sync.remove(&id);
            if self.sync.len() < 2 {
                self.broadcast = false
            }
        }
    }
    pub(super) fn connect(&mut self, id: Id) {
        self.disconnect(id);
        let Some(t) = self.tabs.get_mut(&id) else {
            return;
        };
        let size = self.sessions.get(t.sid).unwrap().options();
        let result = t
            .profile
            .endpoint()
            .map_err(|_| ChannelError::InvalidEndpoint)
            .and_then(|ep| Link::open(self.ctx.clone(), ep, size));
        match result {
            Ok(link) => {
                t.link = Some(link);
                t.status = Status::Connecting;
            }
            Err(e) => {
                t.status = Status::Failed(e);
            }
        }
    }
    pub(super) fn close(&mut self, id: Id) {
        self.disconnect(id);
        self.groups.close(id);
        if let Some(t) = self.tabs.remove(&id) {
            let _ = self.sessions.close(t.sid);
        }
    }
    pub(super) fn close_request(&mut self, ids: Vec<Id>) {
        if ids
            .iter()
            .any(|id| self.tabs.get(id).is_some_and(|t| t.files.busy()))
        {
            self.dialog = Some(Dialog::Close(ids));
        } else {
            for id in ids {
                self.close(id);
            }
        }
    }
    pub(super) fn split(&mut self, target: Id, side: Placement) {
        let Some(t) = self.tabs.get(&target) else {
            return;
        };
        let Some(info) = self.groups.info(target) else {
            return;
        };
        let p = t.profile.clone();
        let key = info.profile.clone();
        self.select(target);
        self.open(p, key);
        if !self.groups.relocate(self.next_id, target, side) {
            self.note = "Cannot split further".into();
        }
    }
    pub(super) fn term(&self, id: Id) -> Option<&Terminal> {
        self.sessions.get(self.tabs.get(&id)?.sid).ok()?.terminal()
    }
    pub(super) fn toggle_log(&mut self, id: Id) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        let sid = tab.sid;
        if self.sessions.get(sid).unwrap().is_logging() {
            let _ = self.sessions.stop_logging(sid);
        } else if self
            .sessions
            .start_logging(sid, &self.config.log_directory(), self.config.log_limits())
            .is_err()
        {
            self.note = "Cannot start recording".into();
        }
    }
    pub(super) fn resize(&mut self, id: Id, cols: usize, rows: usize) {
        let t = &self.tabs[&id];
        let size = self.sessions.get(t.sid).unwrap().options();
        let max_cols = (4_000_000 / (size.scrollback() + rows)).min(262_144 / rows);
        let cols = cols.min(max_cols);
        if (size.columns(), size.rows()) == (cols, rows) {
            return;
        }
        let Ok(next) = size.resized(cols, rows) else {
            return;
        };
        if let Some(link) = &t.link {
            if link.send(Request::Resize(next)).is_err() {
                self.ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
        }
        let _ = self.sessions.resize(t.sid, cols, rows);
    }
    pub(super) fn send_to(&mut self, id: Id, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        let Some(t) = self.tabs.get_mut(&id) else {
            return;
        };
        if let Some(link) = &t.link {
            match link.send(Request::Input(bytes)) {
                Ok(()) => {
                    t.view.follow();
                    t.screen.selection = None;
                }
                Err(e) => self.note = e.to_string(),
            }
        } else {
            self.note = "Session disconnected".into();
        }
    }
    pub(super) fn targets(&self, id: Id) -> Vec<Id> {
        if id != SHELL && self.broadcast && self.sync.contains(&id) {
            self.sync.iter().copied().collect()
        } else {
            vec![id]
        }
    }
    pub(super) fn input(&mut self, id: Id, bytes: Vec<u8>) {
        for target in self.targets(id) {
            self.send_to(target, bytes.clone());
        }
    }
    pub(super) fn drain(&mut self) {
        self.retiring.retain(|task| !task.is_finished());
        let start = Instant::now();
        let ids: Vec<_> = self.tabs.keys().copied().collect();
        for t in self.tabs.values_mut() {
            t.files.poll(&self.ctx);
        }
        for offset in 0..ids.len() {
            let index = (self.rotate + offset) % ids.len();
            let id = ids[index];
            let sid = self.tabs[&id].sid;
            for n in 0..8 {
                let Some(link) = self.tabs[&id].link.as_ref() else {
                    break;
                };
                let update = match link.output.try_recv() {
                    Ok(event) => event,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => Update::Failed(ChannelError::Closed),
                };
                match update {
                    Update::Ready => {
                        let _ = self.sessions.start(sid);
                        let t = self.tabs.get_mut(&id).unwrap();
                        t.status = Status::Running;
                        t.screen = Default::default();
                        let timestamps = t.view.timestamps;
                        t.view = TerminalView::default();
                        t.view.timestamps = timestamps;
                        if self.config.auto_log() {
                            self.toggle_log(id);
                        }
                    }
                    Update::Data(bytes) => {
                        let _ = self.sessions.feed(sid, &bytes);
                        if let Ok(reply) = self.sessions.take_replies(sid) {
                            self.send_reply(id, reply);
                        }
                    }
                    end => {
                        self.disconnect(id);
                        self.tabs.get_mut(&id).unwrap().status = match end {
                            Update::Exit(code) => Status::Exited(code),
                            Update::Failed(e) => Status::Failed(e),
                            _ => unreachable!(),
                        };
                        break;
                    }
                }
                if start.elapsed() >= Duration::from_millis(5) {
                    self.rotate = index + 1;
                    self.ctx.request_repaint();
                    return;
                }
                if n == 7 {
                    self.ctx.request_repaint();
                }
            }
        }
    }
    fn send_reply(&mut self, id: Id, reply: Vec<u8>) {
        if !reply.is_empty() {
            if let Some(link) = &self.tabs[&id].link {
                if let Err(e) = link.send(Request::Input(reply)) {
                    self.note = e.to_string();
                }
            }
        }
    }
    pub(super) fn save_layout(&mut self) {
        self.note = match self.layout.as_ref().map(|p| self.groups.save(p)) {
            Some(Ok(())) => "Layout saved",
            Some(Err(_)) => "Cannot save layout",
            None => "Temporary workspace",
        }
        .into();
    }
    pub(super) fn apply(&mut self, config: Config) -> Result<(), String> {
        self.store
            .as_mut()
            .ok_or("Settings unavailable")?
            .save(&config)
            .map_err(|e| e.to_string())?;
        self.config = config;
        Ok(())
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        for tab in self.tabs.values_mut() {
            if let Some(link) = tab.link.take() {
                self.retiring.push(link.retire());
            }
        }
        // Only at application shutdown. Tab close and reconnect never wait.
        let deadline = Instant::now() + Duration::from_secs(2);
        while !self.retiring.is_empty() && Instant::now() < deadline {
            self.retiring.retain(|task| !task.is_finished());
            if !self.retiring.is_empty() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        if let Some(path) = &self.layout {
            let _ = self.groups.save(path);
        }
    }
}
