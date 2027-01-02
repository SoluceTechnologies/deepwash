use std::sync::Arc;

use plist::{Dictionary, Value};

use super::add_bundle;
use crate::applications::macos::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Identifier, Source, TraceKind};
use crate::model::{CancelToken, Size};
use crate::platform::Mounts;
use crate::scan::Walker;

fn name_bundle(identifier: &str) -> Vec<Identifier> {
    vec![Identifier::BundleId(identifier.into())]
}

#[test]
fn bundles_of_both_folders_and_of_their_subfolders_are_listed() {
    let machine = TestMachine::new();
    add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
    add_bundle(
        &machine,
        "Applications/Acme Suite/Notes.app",
        "com.acme.notes",
    );
    add_bundle(&machine, "home/lena/Applications/Draw.app", "com.acme.draw");
    add_bundle(
        &machine,
        "Applications/Draw.app/Contents/Helper.app",
        "com.acme.helper",
    );
    machine.write("Applications/readme.txt", "");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert!(installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
    assert_eq!(
        list_names(&installed.applications),
        ["Draw", "Draw", "Notes"]
    );
    let draw = &installed.applications[0];
    assert_eq!(draw.source, Source::Bundle);
    assert_eq!(draw.identifiers, name_bundle("com.acme.draw"));
    assert_eq!(draw.version.as_deref(), Some("2.1"));
    assert_eq!(draw.locked, None);
}

#[test]
fn an_information_file_in_the_binary_form_is_read() {
    let machine = TestMachine::new();
    let mut information = Dictionary::new();
    information.insert("CFBundleIdentifier".into(), "com.acme.draw".into());
    information.insert("CFBundleVersion".into(), "77".into());
    information.insert("CFBundleName".into(), "Acme Draw".into());
    let mut content = Vec::new();
    let information = Value::Dictionary(information);
    information.to_writer_binary(&mut content).unwrap();
    machine.write("Applications/Draw.app/Contents/Info.plist", content);
    let installed = machine.list(list);
    let draw = &installed.applications[0];
    assert_eq!(draw.identifiers, name_bundle("com.acme.draw"));
    assert_eq!(draw.version.as_deref(), Some("77"));
    assert_eq!(draw.name_in_information.as_deref(), Some("Acme Draw"));
}

#[test]
fn a_name_in_the_information_file_is_kept_only_as_it_is_written() {
    for (written, expected) in [
        ("Acme Draw", Some("Acme Draw")),
        (" Draw", None),
        ("Dr\u{202e}aw", None),
        ("", None),
    ] {
        let machine = TestMachine::new();
        let information = format!(
            "<plist version=\"1.0\"><dict><key>CFBundleName</key>\
             <string>{written}</string></dict></plist>"
        );
        machine.write("Applications/Other.app/Contents/Info.plist", information);
        let installed = machine.list(list);
        let other = &installed.applications[0];
        assert_eq!(other.name, "Other");
        assert_eq!(other.name_in_information.as_deref(), expected, "{written}");
    }
}

#[test]
fn a_damaged_information_file_names_its_bundle_and_keeps_the_others() {
    let deep = format!(
        "<plist version=\"1.0\">{}</plist>",
        "<array>".repeat(100_000)
    );
    for damaged in ["", "bplist00 and nothing", "<plist><dict><key>", &deep] {
        let machine = TestMachine::new();
        add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
        machine.write("Applications/Broken.app/Contents/Info.plist", damaged);
        let installed = machine.list(list);
        assert_eq!(list_names(&installed.applications), ["Draw"]);
        assert_eq!(installed.unreadable.len(), 1);
        assert!(installed.unreadable[0].why.contains("Broken.app"));
        assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
    }
}

#[test]
fn an_identifier_that_could_be_a_path_is_not_one_and_is_told() {
    for identifier in [
        "../../Documents",
        "com/acme",
        "com..acme",
        ".com.acme",
        "-com.acme",
        "",
    ] {
        let machine = TestMachine::new();
        add_bundle(&machine, "Applications/Draw.app", identifier);
        let installed = machine.list(list);
        assert_eq!(installed.applications[0].identifiers, [], "{identifier}");
        assert!(installed.unreadable[0].why.contains("Draw.app"));
        assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
    }
}

#[test]
fn a_bundle_reached_by_a_link_is_listed_once() {
    let machine = TestMachine::new();
    add_bundle(&machine, "opt/Draw.app", "com.acme.draw");
    machine.link("Applications/Draw.app", machine.root.join("opt/Draw.app"));
    machine.link("home/lena/Applications/Same.app", "../../../opt/Draw.app");
    machine.link("Applications/Loop", machine.root.join("Applications"));
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    let place = installed.applications[0].place.clone();
    assert_eq!(place, Some(machine.root.join("opt/Draw.app")));
}

#[test]
fn a_bundle_on_a_disk_that_is_not_there_makes_the_list_incomplete() {
    let mut machine = TestMachine::new();
    add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
    machine.mount_a_server("Volumes/Share");
    add_bundle(&machine, "Volumes/Share/Far.app", "com.acme.far");
    machine.link(
        "Applications/Far.app",
        machine.root.join("Volumes/Share/Far.app"),
    );
    machine.link("Applications/Gone.app", "/Volumes/Gone/Gone.app");
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    let reasons: Vec<&str> = installed
        .unreadable
        .iter()
        .map(|problem| problem.why.as_str())
        .collect();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(reasons[0].contains("Far.app") && reasons[0].contains("on a server"));
    assert!(reasons[1].contains("Gone.app"));
}

#[test]
fn a_folder_of_bundles_that_is_not_there_is_a_doubt() {
    for link in ["Applications/Suite", "home/lena/Applications"] {
        let machine = TestMachine::new();
        add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
        machine.link(link, "/Volumes/Gone/Suite");
        let installed = machine.list(list);
        assert_eq!(list_names(&installed.applications), ["Draw"]);
        assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
    }
}

#[test]
fn the_size_of_a_bundle_is_measured_afterwards() {
    let machine = TestMachine::new();
    add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
    machine.write("Applications/Draw.app/Contents/data", vec![1; 100_000]);
    let installed = machine.list(list);
    let mut draw = find(&installed.applications, "Draw").clone();
    assert_eq!(draw.size, Size::Unknown);
    let walker = Walker::new(Some(1), Arc::new(Mounts::load().unwrap())).unwrap();
    draw.measure(&walker, &CancelToken::new());
    assert!(matches!(draw.size, Size::Exact(100_000..)), "{draw:?}");
}
