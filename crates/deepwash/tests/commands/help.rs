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

#[test]
fn the_help_of_a_command_shows_only_the_options_that_it_takes() {
    let home = MadeUpHome::new();
    for (command, options) in [
        (&["purge"][..], 4),
        (&["optimize"], 4),
        (&["remove"], 3),
        (&["analyze"], 0),
        (&["status"], 0),
        (&["history"], 0),
        (&["rules"], 0),
        (&["rules", "list"], 0),
        (&["config"], 0),
    ] {
        let help = home.run(&[command, &["--help"]].concat()).results;
        let all = ["--apply", "--yes", "--dry-run", "--no-journal"];
        for (place, option) in all.into_iter().enumerate() {
            let is_shown = help
                .lines()
                .any(|line| line.contains(&format!("{option} ")));
            let is_shown = is_shown || help.contains(&format!("{option}\n"));
            assert_eq!(is_shown, place < options, "{command:?} {option}: {help}");
        }
        assert!(help.contains("--json"), "{help}");
    }
}

#[test]
fn an_option_before_the_command_is_shown_after_a_command_that_takes_it() {
    let home = MadeUpHome::new();
    for (arguments, advice) in [
        (["--select", "x", "optimize"], "deepwash optimize --select"),
        (["--select", "x", "analyze"], "deepwash purge --select"),
        (
            ["--min-size", "1G", "optimize"],
            "deepwash purge --min-size",
        ),
        (
            ["--older-than", "5", "clean"],
            "deepwash clean --older-than",
        ),
        (["--host", "x", "status"], "deepwash docker --host"),
        (["--name", "x", "docker"], "deepwash purge --name"),
    ] {
        let ran = home.run(&arguments);
        assert_eq!(ran.code, 2);
        assert!(ran.messages.contains(advice), "{ran:?}");
    }
}

#[test]
fn only_a_command_that_can_remove_says_that_nothing_was_removed() {
    let home = MadeUpHome::new();
    for (arguments, is_said) in [
        (&["purge", "missing"][..], true),
        (&["remove", "--no-journal"], true),
        (&["analyze", "missing"], false),
        (&["history", "--apply"], false),
        (&["rules", "explain", "missing"], false),
        (&["touchid", "on"], false),
    ] {
        let ran = home.run(arguments);
        assert_ne!(ran.code, 0, "{ran:?}");
        let is_there = ran.messages.contains("Nothing was removed.");
        assert_eq!(is_there, is_said, "{arguments:?}: {ran:?}");
    }
}
