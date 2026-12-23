use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;

use super::fixtures::{Workshop, write_aged_file};
use crate::model::State;
use crate::safety::tests::fixtures::report_not_run;

#[cfg(unix)]
fn list_odd_names() -> Vec<OsString> {
    use std::os::unix::ffi::OsStringExt;
    let mut names: Vec<OsString> = [
        "line\nbreak",
        "line%0Abreak",
        "line\u{FFFD}break",
        "escape\x1b[31m",
        "turned\u{202E}around",
        " -rf ",
        "[ab]*",
        ":(top)",
        "\"quoted\"",
    ]
    .map(OsString::from)
    .into();
    if cfg!(target_os = "linux") {
        names.push(OsString::from_vec(b"line\xffbreak".to_vec()));
        names.push(OsString::from_vec(b"line\xfebreak".to_vec()));
    }
    names
}

#[cfg(windows)]
fn list_odd_names() -> Vec<OsString> {
    use std::os::windows::ffi::OsStringExt;
    vec![
        OsString::from("line%0Abreak"),
        OsString::from("turned\u{202E}around"),
        OsString::from("[ab]"),
        OsString::from("-rf"),
        OsString::from_wide(&[0x61, 0xD800, 0x62]),
        OsString::from_wide(&[0x61, 0xD801, 0x62]),
    ]
}

#[test]
fn odd_names_give_distinct_readable_identifiers() {
    let workshop = Workshop::new();
    let names = list_odd_names();
    let mut created = 0;
    for name in &names {
        let project = workshop.path("").join(name);
        if fs::create_dir(&project).is_err() {
            report_not_run("this filesystem refuses an odd name");
            continue;
        }
        write_aged_file(&project.join("Cargo.toml"), "", 30);
        write_aged_file(&project.join("target/output"), "content", 30);
        created += 1;
    }
    let found = workshop.scan();
    let identifiers: HashSet<&str> = found.list_ids().into_iter().collect();
    assert_eq!(identifiers.len(), created, "{identifiers:#?}");
    for item in &found.items {
        assert!(item.preselected, "{}", item.id);
        for text in [&item.id, &item.group, &item.label] {
            assert!(!text.contains(['\n', '\x1b', '\u{202E}']), "{text:?}");
        }
        workshop.ask_guard(item).unwrap();
    }
}

#[test]
fn odd_names_are_asked_about_correctly() {
    let workshop = Workshop::new();
    workshop.write("mono/README.md");
    let names: Vec<OsString> = list_odd_names()
        .into_iter()
        .filter(|name| cfg!(unix) || name.to_str().is_some())
        .collect();
    for name in &names {
        let project = workshop.path("mono").join(name);
        if fs::create_dir(&project).is_err() {
            return report_not_run("this filesystem refuses an odd name");
        }
        write_aged_file(&project.join("package.json"), "", 30);
        write_aged_file(&project.join("dist/bundle.js"), "content", 30);
        write_aged_file(&project.join(".next/kept"), "content", 30);
        write_aged_file(&project.join("coverage/new-work"), "content", 30);
    }
    workshop.start_repository("mono", "dist\n");
    workshop.git("mono", &["add", "*/kept"]);
    let found = workshop.scan();
    assert_eq!(found.items.len(), 3 * names.len());
    for item in &found.items {
        let is_offered = item.state == State::Available;
        assert_eq!(is_offered, item.label.ends_with("dist"), "{}", item.id);
    }
}
