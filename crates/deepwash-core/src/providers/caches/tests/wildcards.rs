use std::fs;

use super::fixtures::Workshop;
use crate::safety::tests::fixtures::link_to_folder;

#[test]
fn a_wildcard_matches_one_entry_and_never_a_link() {
    let workshop = Workshop::new(&[
        ("one", "paths.linux = ['~/.one/*']"),
        ("two", "paths.linux = ['~/.two/*/Cache']"),
    ]);
    workshop.write(".one/folder/deep/entry");
    workshop.write(".one/file");
    workshop.write(".two/a/Cache/entry");
    workshop.write(".two/a/b/Cache/entry");
    workshop.write(".two/Cache/entry");
    workshop.write(".two/file");
    workshop.write("work/Cache/letter");
    link_to_folder(&workshop.path("work"), &workshop.path(".one/link"));
    link_to_folder(&workshop.path("work"), &workshop.path(".two/link"));
    link_to_folder(
        &workshop.path(".one/folder/deep"),
        &workshop.path(".one/link inside"),
    );
    link_to_folder(
        &workshop.path(".two/a/b"),
        &workshop.path(".two/link inside"),
    );
    let plan = workshop.scan();
    let expected = [".one/file", ".one/folder", ".two/a/Cache"];
    assert_eq!(workshop.list_places(&plan), expected);
    assert!(plan.notes.is_empty(), "{:?}", plan.notes);
}

#[test]
fn a_wildcard_never_matches_a_name_that_may_hold_data() {
    let workshop = Workshop::new(&[
        ("electron", "paths.linux = ['~/.config/App/*/Cache']"),
        ("whole", "paths.linux = ['~/.whole/*']"),
    ]);
    for name in [
        "User",
        "Partitions",
        "partitions",
        "Backups",
        "Cookies-journal",
        "history-WAL",
        "Web Data-shm",
        ".git",
        "12",
    ] {
        workshop.write(&format!(".config/App/{name}/Cache/entry"));
        workshop.write(&format!(".whole/{name}/entry"));
    }
    assert_eq!(workshop.list_found(), [".config/App/12/Cache", ".whole/12"]);
}

#[test]
fn a_name_of_keep_stays_whatever_its_letter_case() {
    let workshop = Workshop::new(&[(
        "tool",
        "paths.linux = ['~/.tool/*']\nkeep = ['settings', 'token.json']",
    )]);
    for name in ["settings/a", "Settings 2/a", "token.json", "pages/a"] {
        workshop.write(&format!(".tool/{name}"));
    }
    assert_eq!(workshop.list_found(), [".tool/Settings 2", ".tool/pages"]);
    fs::rename(
        workshop.path(".tool/settings"),
        workshop.path(".tool/SETTINGS"),
    )
    .unwrap();
    assert_eq!(workshop.list_found(), [".tool/Settings 2", ".tool/pages"]);
}

#[test]
fn a_match_inside_another_one_of_the_same_rule_is_listed_too() {
    let workshop = Workshop::new(&[("tool", "paths.linux = ['~/.a/*/*', '~/.a/b']")]);
    workshop.write(".a/b/c/entry");
    workshop.write(".a/d/e/entry");
    assert_eq!(workshop.list_found(), [".a/b", ".a/b/c", ".a/d/e"]);
}

#[cfg(unix)]
#[test]
fn a_match_that_is_neither_a_file_nor_a_folder_is_left_out() {
    let workshop = Workshop::new(&[("tool", "paths.linux = ['~/.a/*', '~/.b/socket']")]);
    for folder in [".a", ".b"] {
        fs::create_dir(workshop.path(folder)).unwrap();
        let socket = workshop.path(folder).join("socket");
        std::os::unix::net::UnixListener::bind(socket).unwrap();
    }
    assert!(workshop.list_found().is_empty());
}
