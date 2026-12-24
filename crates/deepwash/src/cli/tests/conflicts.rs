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
        &["history", "--select", "x"],
        &["config", "--older-than", "3"],
        &["completion", "bash", "--json"],
        &["--apply"],
        &["--json"],
    ] {
        assert!(find(arguments).is_some(), "{arguments:?}");
    }
    for arguments in [
        &["--apply", "purge", "--yes"][..],
        &["purge", "--json", "--no-tui"],
        &["history", "--json", "--no-color"],
        &[],
    ] {
        assert_eq!(find(arguments), None, "{arguments:?}");
    }
}

#[test]
fn options_removed_since_the_first_version_have_no_meaning() {
    for option in [&["-e"][..], &["--execute"], &["-n", "x"], &["--system"]] {
        let arguments = ["deepwash", "purge"].iter().chain(option);
        assert!(Cli::try_parse_from(arguments).is_err(), "{option:?}");
    }
}
