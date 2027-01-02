use std::ffi::OsString;

use crate::cli::{find_command, legacy_hint};

fn hint(arguments: &[&str]) -> Option<String> {
    let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    legacy_hint(&arguments)
}

#[test]
fn new_forms_have_no_hint() {
    for arguments in [
        &["purge", ".", "--apply"][..],
        &["purge", "--name", "x"],
        &["purge", "--name=x", "--no-journal", "--no-tui"],
        &["purge", "--exclude", "x"],
        &["purge", "--", "-n"],
        &["purge", "--", "clean"],
        &["purge", "clean"],
        &["--select", "clean", "purge"],
        &["clean"],
        &["clean", "--apply", "--yes"],
        &["clean", "--json", "--no-tui", "--dry-run", "--no-journal"],
        &["clean", "--min-size", "1G", "--older-than", "30"],
        &["clean", "--min-size=1G"],
        &["clean", "--select", "/tmp/x", "--exclude=/tmp/y"],
        &["--no-color", "clean", "--debug"],
        &["help", "clean"],
        &["rules", "explain", "clean"],
        &["history"],
        &["-y", "purge"],
        &[],
    ] {
        assert_eq!(hint(arguments), None, "{arguments:?}");
    }
}

#[test]
fn several_old_options_give_one_new_form() {
    let text = hint(&["clean", ".", "-n", "x", "-m", "1G", "--execute"]).unwrap();
    let new_form = "deepwash purge PATH --name NAME --min-size SIZE --apply";
    assert!(text.contains(new_form), "{text}");
}

#[test]
fn an_old_form_of_clean_names_only_the_commands_that_it_may_mean() {
    let caches = "'deepwash clean";
    let projects = "'deepwash purge PATH";
    for (arguments, expected) in [
        (&["clean", "--execute"][..], vec![caches, projects]),
        (&["c"], vec![caches, projects]),
        (&["-m", "1G", "clean"], vec![caches, projects]),
        (&["clean", "-m", "1G"], vec![caches, projects]),
        (&["clean", "."], vec![projects]),
        (&["clean", "--", "."], vec![projects]),
        (&["clean", "--", "-e"], vec![projects]),
        (&["clean", ""], vec![projects]),
        (&["clean", "--name", "x"], vec![projects]),
        (&["clean", "--system"], vec![caches]),
        (&["clean", ".", "-s"], vec![caches, projects]),
    ] {
        let text = hint(arguments).unwrap();
        let (_, forms) = text.split_once("takes no path. ").unwrap();
        for form in [caches, projects] {
            let is_named = forms.contains(form);
            assert_eq!(is_named, expected.contains(&form), "{arguments:?} {text}");
        }
    }
}

#[test]
fn the_command_is_found_after_the_values_of_options() {
    let find = |arguments: &[&str]| {
        let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
        find_command(&arguments)
    };
    assert_eq!(find(&["--min-size", "1G", "purge", "x"]).unwrap(), "purge");
    assert_eq!(find(&["--json"]), None);
}
