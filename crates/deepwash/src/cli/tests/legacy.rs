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
fn the_command_is_found_after_the_values_of_options() {
    let find = |arguments: &[&str]| {
        let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
        find_command(&arguments)
    };
    assert_eq!(find(&["--min-size", "1G", "purge", "x"]).unwrap(), "purge");
    assert_eq!(find(&["--json"]), None);
}
