use clap::{CommandFactory, Parser};

use crate::cli::{Cli, find_conflict};

fn find(arguments: &[&str]) -> Option<String> {
    let arguments = ["deepwash"].iter().chain(arguments);
    find_conflict(&Cli::try_parse_from(arguments).unwrap())
}

#[test]
fn the_definition_of_the_command_line_is_consistent() {
    Cli::command().debug_assert();
}

#[test]
fn a_dry_run_always_wins_over_apply() {
    for (arguments, may_remove) in [
        (&["purge"][..], false),
        (&["purge", "--apply"], true),
        (&["--apply", "purge"], true),
        (&["--dry-run", "purge", "--apply", "--yes"], false),
        (&["--apply", "purge", "--dry-run"], false),
    ] {
        let arguments = ["deepwash"].iter().chain(arguments);
        let cli = Cli::try_parse_from(arguments).unwrap();
        assert_eq!(cli.global.may_remove(), may_remove, "{cli:?}");
    }
}

#[test]
fn an_option_without_effect_is_a_conflict() {
    for arguments in [
        &["purge", "--yes"][..],
        &["purge", "--yes", "--dry-run"],
        &["clean", "--yes"],
        &["rules", "--apply"],
        &["rules", "list", "--dry-run"],
        &["rules", "explain", "npm-cache", "--no-journal"],
        &["history", "--apply"],
        &["config", "--no-journal"],
        &["completion", "bash", "--json"],
        &["docker", "--yes"],
        &["docker", "--confirm", "default"],
        &["docker", "--all", "--confirm", "default"],
        &["docker", "--apply", "--confirm", "default"],
        &["docker", "--all", "--select", "x"],
        &["docker", "--all", "--min-size", "1M"],
        &["docker", "--all", "--older-than", "1"],
        &["docker", "--all", "--stopped-older-than", "1"],
        &["docker", "--all", "--cache-older-than", "1"],
        &["--apply"],
    ] {
        assert!(find(arguments).is_some(), "{arguments:?}");
    }
    for arguments in [
        &["--apply", "purge", "--yes"][..],
        &[],
        &["--json", "--debug", "--no-tui"],
        &["clean", "--apply", "--yes", "--no-journal"],
        &["rules", "--json"],
        &["purge", "--json", "--no-tui"],
        &["history", "--json", "--no-color"],
        &["docker", "--all", "--exclude", "x"],
        &[
            "docker",
            "--all",
            "--apply",
            "--yes",
            "--confirm",
            "default",
        ],
        &["docker", "--all", "--apply", "--dry-run", "--confirm", "x"],
        &["docker", "--stopped-older-than", "0", "--select", "x"],
        &[],
    ] {
        assert_eq!(find(arguments), None, "{arguments:?}");
    }
}

#[test]
fn an_option_with_a_value_is_never_read_before_the_command() {
    for option in [
        "--select",
        "--exclude",
        "--min-size",
        "--older-than",
        "--name",
    ] {
        let before = ["deepwash", option, "1", "purge"];
        assert!(Cli::try_parse_from(before).is_err(), "{option}");
        let elsewhere = ["deepwash", "history", option, "1"];
        assert!(Cli::try_parse_from(elsewhere).is_err(), "{option}");
    }
    for option in [
        "--context",
        "--host",
        "--confirm",
        "--stopped-older-than",
        "--cache-older-than",
    ] {
        let before = ["deepwash", option, "1", "docker"];
        assert!(Cli::try_parse_from(before).is_err(), "{option}");
        let after = ["deepwash", "docker", option, "1"];
        assert!(Cli::try_parse_from(after).is_ok(), "{option}");
        let elsewhere = ["deepwash", "purge", option, "1"];
        assert!(Cli::try_parse_from(elsewhere).is_err(), "{option}");
    }
    let command = Cli::command();
    for option in command
        .get_arguments()
        .filter(|option| option.is_global_set())
    {
        let takes_value = option.get_action().takes_values();
        assert!(!takes_value, "{option} would lose the value given first");
    }
}

#[test]
fn an_option_without_a_value_counts_on_each_side_of_the_command() {
    let read = |arguments: &[&str]| {
        let arguments = ["deepwash"].iter().chain(arguments);
        format!("{:?}", Cli::try_parse_from(arguments).unwrap().global)
    };
    for option in [
        "--json",
        "--no-tui",
        "--dry-run",
        "--no-journal",
        "--debug",
        "--no-color",
    ] {
        let after = read(&["purge", option]);
        assert_ne!(after, read(&["purge"]), "{option}");
        assert_eq!(after, read(&[option, "purge"]), "{option}");
        assert_eq!(after, read(&[option, "purge", option]), "{option}");
    }
}

#[test]
fn options_removed_since_the_first_version_have_no_meaning() {
    for option in [&["-e"][..], &["--execute"], &["-n", "x"], &["--system"]] {
        let arguments = ["deepwash", "purge"].iter().chain(option);
        assert!(Cli::try_parse_from(arguments).is_err(), "{option:?}");
    }
}
