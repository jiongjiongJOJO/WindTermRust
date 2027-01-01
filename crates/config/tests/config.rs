use windterm_config::{Config, ConfigError, Theme};
use windterm_session::{Protocol, SessionError, SessionState};
use windterm_terminal::{Color, Rgb, Style, TerminalOptions};

#[test]
fn defaults_start_a_local_screen_and_sparse_sections_inherit_defaults() {
    let c = Config::from_toml("").unwrap();
    assert_eq!(c.terminal(), TerminalOptions::default());
    assert_eq!(c.theme(), &Theme::NIGHT);
    let sessions = c.create_sessions().unwrap();
    let id = sessions.selected().unwrap();
    assert_eq!(sessions.get(id).unwrap().state(), SessionState::Running);
    assert_eq!(sessions.get(id).unwrap().protocol(), Protocol::Shell);
    let c = Config::from_toml("[terminal]\ncolumns = 60").unwrap();
    assert_eq!(c.terminal(), TerminalOptions::new(60, 24, 2000).unwrap());
}

#[test]
fn sample_file_round_trips_and_starts_only_enabled_profiles() {
    let c = Config::load(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/windterm.toml"
    ))
    .unwrap();
    let saved = c.to_toml().unwrap();
    let c = Config::from_toml(&saved).unwrap();
    assert_eq!(c.to_toml().unwrap(), saved);
    assert_eq!(c.terminal(), TerminalOptions::new(96, 28, 3000).unwrap());
    assert_eq!(c.theme().cursor, Rgb(94, 218, 193));
    assert_eq!(c.theme().palette, Theme::NIGHT.palette);
    let sessions = c.create_sessions().unwrap();
    assert_eq!(sessions.iter().len(), 2);
    assert_eq!(sessions.selected(), sessions.find("work"));
    let idle = sessions.get(sessions.find("monitor").unwrap()).unwrap();
    assert_eq!(idle.state(), SessionState::Idle);
    assert!(idle.terminal().is_none());
}

#[test]
fn startup_selection_skips_idle_profiles_and_preserves_order() {
    let c = Config::from_toml(
        r#"
        [[sessions]]
        name = "first"
        protocol = "ssh"
        startup = false
        [[sessions]]
        name = "second"
        protocol = "tmux"
        [[sessions]]
        name = "third"
        protocol = "tcp"
    "#,
    )
    .unwrap();
    let m = c.create_sessions().unwrap();
    assert_eq!(m.selected(), m.find("second"));
    assert_eq!(
        m.iter().map(|s| s.state()).collect::<Vec<_>>(),
        [
            SessionState::Idle,
            SessionState::Running,
            SessionState::Running
        ]
    );
}

#[test]
fn invalid_files_fail_before_startup_without_echoing_input() {
    for (text, expected) in [
        ("[terminal]\nrows = 0", ConfigError::InvalidTerminalSize),
        ("theme = 'missing'", ConfigError::UnknownTheme),
        ("[themes.day]", ConfigError::InvalidTheme),
        (
            "[themes.test]\ncursor = '#00界a'",
            ConfigError::InvalidTheme,
        ),
        (
            "[themes.test]\nbackground = '#12345Z'",
            ConfigError::InvalidTheme,
        ),
        (
            "[themes.test]\npalette = ['#123456']",
            ConfigError::InvalidToml,
        ),
        ("[terminal]\nrowz = 25", ConfigError::InvalidToml),
        (
            "[[sessions]]\nname = 'demo'\nprotocol = 'other'",
            ConfigError::InvalidToml,
        ),
        (
            "[[sessions]]\nname = ' ' \nprotocol = 'tcp'",
            ConfigError::Session(SessionError::InvalidName),
        ),
        (
            "sessions = [{name='a',protocol='tcp'}, {name='a',protocol='sftp'}]",
            ConfigError::Session(SessionError::DuplicateName),
        ),
    ] {
        assert_eq!(Config::from_toml(text).unwrap_err(), expected);
    }
    let err = Config::from_toml("unexpected = 'example-value'").unwrap_err();
    assert!(!err.to_string().contains("example-value"));
    assert_eq!(
        Config::from_toml(&" ".repeat(1024 * 1024 + 1)).unwrap_err(),
        ConfigError::TooLarge
    );
    let mut profiles = String::new();
    for i in 0..5 {
        write!(profiles, "\n[[sessions]]\nname='{i}'\nprotocol='tcp'").unwrap();
    }
    let cfg = format!("[terminal]\ncolumns=512\nrows=512{profiles}");
    assert_eq!(
        Config::from_toml(&cfg).unwrap_err(),
        ConfigError::SessionLimit
    );
}

#[test]
fn all_color_ranges_resolve_and_theme_switching_preserves_logical_colors() {
    let mut c = Config::default();
    let mut sessions = c.create_sessions().unwrap();
    let id = sessions.selected().unwrap();
    sessions.feed(id, b"\x1b[31;48;2;1;2;3mX").unwrap();
    let cell = &sessions
        .get(id)
        .unwrap()
        .terminal()
        .unwrap()
        .screen()
        .rows()[0]
        .cells()[0];
    assert_eq!(
        c.theme().resolve(cell.style).foreground,
        Theme::NIGHT.palette[1]
    );
    assert_eq!(c.select_theme("missing"), Err(ConfigError::UnknownTheme));
    assert_eq!(c.theme_name(), "night");
    c.select_theme("day").unwrap();
    let colors = c.theme().resolve(cell.style);
    assert_eq!(colors.foreground, Theme::DAY.palette[1]);
    assert_eq!(colors.background, Rgb(1, 2, 3));
    let theme = c.theme();
    assert_eq!(theme.indexed(16), Rgb(0, 0, 0));
    assert_eq!(theme.indexed(67), Rgb(95, 135, 175));
    assert_eq!(theme.indexed(231), Rgb(255, 255, 255));
    assert_eq!(theme.indexed(232), Rgb(8, 8, 8));
    assert_eq!(theme.indexed(255), Rgb(238, 238, 238));
    let mut style = Style {
        inverse: true,
        foreground: Color::Indexed(1),
        ..Style::default()
    };
    assert_eq!(theme.resolve(style).foreground, theme.background);
    style.hidden = true;
    let colors = theme.resolve(style);
    assert_eq!(colors.foreground, colors.background);
    assert_eq!(colors.background, theme.palette[1]);
}

#[test]
fn custom_palette_replaces_exactly_sixteen_entries() {
    let entries = (0..16)
        .map(|i| format!("'#0000{i:02x}'"))
        .collect::<Vec<_>>()
        .join(",");
    let cfg = format!("theme='test'\n[themes.test]\nbase='day'\npalette=[{entries}]");
    let c = Config::from_toml(&cfg).unwrap();
    assert_eq!(c.theme().background, Theme::DAY.background);
    assert_eq!(c.theme().indexed(15), Rgb(0, 0, 15));
    assert_eq!(c.theme().indexed(16), Rgb(0, 0, 0));
}

#[test]
fn saved_selection_reloads_and_existing_file_is_preserved() {
    use std::{
        fs,
        io::ErrorKind,
        time::{SystemTime, UNIX_EPOCH},
    };
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let file = std::env::temp_dir().join(format!("windterm-{}-{unique}.toml", std::process::id()));
    let mut c = Config::from_toml(include_str!("../../../examples/windterm.toml")).unwrap();
    assert_eq!(
        c.themes().map(|(name, _)| name).collect::<Vec<_>>(),
        ["day", "harbor", "night"]
    );
    c.select_theme("day").unwrap();
    c.save_new(&file).unwrap();
    c.select_theme("night").unwrap();
    assert_eq!(
        c.save_new(&file),
        Err(ConfigError::Io(ErrorKind::AlreadyExists))
    );
    let saved = Config::load(&file).unwrap();
    fs::remove_file(file).unwrap();
    assert_eq!(saved.theme(), &Theme::DAY);
    assert_eq!(saved.sessions().len(), 2);
}

#[test]
fn live_profiles_round_trip_and_stay_idle_until_explicitly_opened() {
    use windterm_protocol::Endpoint;

    let config = Config::from_toml(
        r#"
        [[sessions]]
        name = "local"
        protocol = "shell"
        connection = { program = "custom-shell" }

        [[sessions]]
        name = "remote"
        protocol = "ssh"
        connection = { host = "test-host" }

        [[sessions]]
        name = "files"
        protocol = "sftp"
        connection = { host = "::1", port = 2222 }

        [[sessions]]
        name = "nvt"
        protocol = "telnet"
        connection = { host = "localhost" }

        [[sessions]]
        name = "stream"
        protocol = "tcp"
        connection = { host = "127.0.0.1", port = 7890 }

        [[sessions]]
        name = "device"
        protocol = "serial"
        connection = { device = "port-1" }
    "#,
    )
    .unwrap();
    assert!(!format!("{config:?}").contains("test-host"));
    let saved = config.to_toml().unwrap();
    let config = Config::from_toml(&saved).unwrap();
    assert_eq!(config.to_toml().unwrap(), saved);
    let p = config.sessions();
    assert!(matches!(
        p[0].endpoint(),
        Ok(Endpoint::Shell {
            program: Some(_),
            ..
        })
    ));
    assert!(matches!(
        p[1].endpoint(),
        Ok(Endpoint::Ssh { port: None, .. })
    ));
    assert!(matches!(
        p[2].endpoint(),
        Ok(Endpoint::Sftp {
            port: Some(2222),
            ..
        })
    ));
    assert!(matches!(
        p[3].endpoint(),
        Ok(Endpoint::Telnet { port: 23, .. })
    ));
    assert!(matches!(
        p[4].endpoint(),
        Ok(Endpoint::Tcp { port: 7890, .. })
    ));
    assert!(matches!(
        p[5].endpoint(),
        Ok(Endpoint::Serial {
            baud_rate: 115200,
            ..
        })
    ));
    assert!(
        config
            .create_profiles()
            .unwrap()
            .iter()
            .all(|s| s.state() == SessionState::Idle)
    );
    assert!(
        config
            .create_sessions()
            .unwrap()
            .iter()
            .all(|s| !s.is_connected())
    );
}

#[test]
fn incompatible_or_incomplete_targets_fail_without_echoing_fields() {
    for (protocol, fields) in [
        ("tcp", "host = 'example'"),
        ("tcp", "host = 'example', port = 0"),
        ("telnet", "host = 'example', baud_rate = 9600"),
        ("ssh", "host = '-example'"),
        ("sftp", "host = 'example:path'"),
        ("serial", "device = 'example', baud_rate = 0"),
        ("shell", "host = 'example'"),
        ("tmux", "program = 'example'"),
    ] {
        let config = format!(
            "[[sessions]]\nname = 'a'\nprotocol = '{protocol}'\nconnection = {{ {fields} }}"
        );
        let error = Config::from_toml(&config).unwrap_err();
        assert_eq!(error, ConfigError::InvalidConnection);
        assert!(!error.to_string().contains("example"));
    }
    let config = Config::from_toml("[[sessions]]\nname='a'\nprotocol='ssh'").unwrap();
    assert!(matches!(
        config.sessions()[0].endpoint(),
        Err(ConfigError::InvalidConnection)
    ));
}

#[test]
fn live_example_covers_every_channel_without_opening_any() {
    let config = Config::from_toml(include_str!("../../../examples/live.toml")).unwrap();
    let profiles = config.create_profiles().unwrap();
    let mut protocols = Vec::new();
    for profile in config.sessions() {
        let target = profile.endpoint().unwrap();
        assert_eq!(profile.protocol, target.protocol());
        let session = profiles.get(profiles.find(&profile.name).unwrap()).unwrap();
        assert!(!session.is_connected());
        protocols.push(target.protocol());
    }
    assert_eq!(
        protocols,
        [
            Protocol::Shell,
            Protocol::Ssh,
            Protocol::Sftp,
            Protocol::Telnet,
            Protocol::Tcp,
            Protocol::Serial
        ]
    );
}
use std::fmt::Write as _;

#[test]
fn routes_terminal_types_and_process_arguments_round_trip() {
    use windterm_protocol::Endpoint;
    let text = r#"
        [terminal]
        term = "vt520"
        [[sessions]]
        name = "process"
        protocol = "custom"
        connection = {program="adapter",args=["one two"]}
        [[sessions]]
        name = "mux"
        protocol = "tmux"
        connection = {tmux_session="work"}
        [[sessions]]
        name = "via"
        protocol = "tcp"
        connection = {host="test.invalid",port=8023,proxy={kind="http",host="localhost",port=3000}}
        [[sessions]]
        name = "ssh"
        protocol = "ssh"
        connection = {host="test.invalid",ssh={x11=true, multiplex=true,jump=["hop1","hop2"],dynamic=[1080],local=[{listen=9020,host="localhost",port=9021}]}}
    "#;
    let parsed = Config::from_toml(text).unwrap();
    let restored = Config::from_toml(&parsed.to_toml().unwrap()).unwrap();
    assert_eq!(restored.terminal().terminal_type().name(), "vt520");
    assert!(matches!(
        restored.sessions()[1].endpoint(),
        Ok(Endpoint::Tmux { .. })
    ));
    for (find, replace) in [
        ("vt520", "bad type"),
        ("tmux_session=\"work\"", "tmux_session=\"-x\""),
        ("port=3000", "port=0"),
        ("hop1", "hop,more"),
        ("1080", "0"),
        ("kind=\"http\"", "kind=\"bad\""),
    ] {
        assert!(Config::from_toml(&text.replace(find, replace)).is_err());
    }
}
