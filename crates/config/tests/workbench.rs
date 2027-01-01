use windterm_config::{Config, ConfigError, QuickAction};
use windterm_session::LogLimits;

#[test]
fn example_uses_two_local_tabs_and_resolves_state_beside_the_configuration() {
    let file =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/workbench.toml");
    let config = Config::load(&file).unwrap();
    assert_eq!(config.create_profiles().unwrap().iter().len(), 2);
    assert!(!config.auto_log());
    let state = file.parent().unwrap().join("../target/workbench");
    assert_eq!(config.layout_file().unwrap(), state.join("layout.toml"));
    assert_eq!(config.log_directory(), state.join("logs"));
}

#[test]
fn workbench_settings_are_opt_in_bounded_and_round_trip() {
    let config = Config::default();
    assert!(!config.auto_log());
    assert!(config.layout_file().is_none());
    assert_eq!(config.workbench().quick_bar[0], QuickAction::Search);
    let config = Config::from_toml(
        r#"
        [workbench]
        timestamps = true
        quick_bar = ["log", "search", "split-horizontal"]
        layout_file = "state/last.toml"
        [logging]
        automatic = true
        directory = "out"
        max_bytes = 512
        keep_files = 2
    "#,
    )
    .unwrap();
    let config = Config::from_toml(&config.to_toml().unwrap()).unwrap();
    assert!(config.auto_log());
    assert!(config.workbench().timestamps);
    assert_eq!(
        config.workbench().quick_bar,
        [
            QuickAction::Log,
            QuickAction::Search,
            QuickAction::SplitHorizontal
        ]
    );
    assert_eq!(config.log_limits(), LogLimits::new(512, 2).unwrap());
    assert!(config.layout_file().unwrap().ends_with("state/last.toml"));
    assert!(config.log_directory().ends_with("out"));
    for input in [
        "[workbench]\nquick_bar = ['log', 'log']",
        "[workbench]\nlayout_file = ''",
        "[logging]\ndirectory = ''",
        "[logging]\nmax_bytes = 3",
        "[logging]\nkeep_files = 0",
        "[logging]\nkeep_files = 65",
    ] {
        assert_eq!(
            Config::from_toml(input).unwrap_err(),
            ConfigError::InvalidWorkbench
        );
    }
    assert_eq!(
        Config::from_toml("[workbench]\nquick_bar = ['other']").unwrap_err(),
        ConfigError::InvalidToml
    );
}
