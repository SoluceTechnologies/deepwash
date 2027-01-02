use crate::support::MadeUpHome;

#[test]
fn the_help_names_the_commands_and_the_overview() {
    let home = MadeUpHome::new();
    let ran = home.run(&["--help"]);
    assert!(ran.results.contains("overview"), "{}", ran.results);
    assert_eq!(ran.code, 0);
    assert!(ran.results.contains("purge"), "{}", ran.results);
    assert!(ran.results.contains("clean"), "{}", ran.results);
    assert!(!ran.results.contains("not available"), "{}", ran.results);
    assert!(ran.results.contains("history"), "{}", ran.results);
}

#[test]
fn version_is_printed() {
    let ran = MadeUpHome::new().run(&["--version"]);
    assert_eq!(ran.code, 0);
    assert!(ran.results.contains(env!("CARGO_PKG_VERSION")), "{ran:?}");
}

#[test]
fn completion_bash_is_not_empty() {
    let home = MadeUpHome::new();
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let ran = home.run(&["completion", shell]);
        assert_eq!(ran.code, 0);
        assert!(ran.results.contains("deepwash"));
    }
}

#[test]
fn options_that_a_command_would_ignore_are_refused() {
    let home = MadeUpHome::new();
    for arguments in [
        ["history", "--apply"],
        ["config", "--dry-run"],
        ["history", "--no-journal"],
    ] {
        let ran = home.run(&arguments);
        assert_eq!(ran.code, 2, "{arguments:?}");
        assert!(ran.messages.contains(arguments[1]), "{}", ran.messages);
    }
}

#[test]
fn config_shows_the_file_its_problems_and_the_values_in_use() {
    let home = MadeUpHome::new();
    let absent = home.run(&["config"]);
    assert_eq!(absent.code, 0);
    assert!(absent.results.contains("config.toml"));
    assert!(absent.results.contains("recent_days = 7"));
    home.write_config("recent_days = 12\nkeep = ['~/precious']");
    let ran = home.run(&["config"]);
    assert!(ran.results.contains("recent_days = 12"), "{}", ran.results);
    assert!(ran.results.contains("precious"), "{}", ran.results);
    let (_, document) = home.run_json(&["config"]);
    assert_eq!(document["config"]["recent_days"], 12);
    home.write_config("keep = [");
    let broken = home.run(&["config"]);
    assert_eq!(broken.code, 3);
    assert!(broken.messages.contains("not valid TOML"));
}
