use super::add_bundle;
use crate::applications::macos::casks::{Cask, tie};
use crate::applications::macos::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Application, Identifier, Installed, Locked, Source, TraceKind};

const CASKS: &str = "opt/homebrew/Caskroom";

fn start_with_casks() -> TestMachine {
    let machine = TestMachine::new();
    add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
    add_bundle(&machine, "Applications/Notes.app", "com.acme.notes");
    let bundle = machine.root.join("Applications/Draw.app");
    machine.link(&format!("{CASKS}/acme-draw/2.1/build/mac/Draw.app"), bundle);
    register(&machine, CASKS, "acme-draw", "json");
    machine.write("usr/local/Caskroom/font-acme/1.002/Acme.ttf", "");
    register(&machine, "usr/local/Caskroom", "font-acme", "rb");
    machine
}

fn register(machine: &TestMachine, casks: &str, token: &str, ending: &str) {
    let folder = format!("{casks}/{token}/.metadata/2.1/20260601120000.123/Casks");
    machine.write(&format!("{folder}/{token}.{ending}"), "");
}

#[test]
fn the_folders_of_the_casks_name_them_and_their_bundles() {
    let installed = start_with_casks().list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(
        list_names(&installed.applications),
        ["Draw", "font-acme", "Notes"]
    );
    let draw = find(&installed.applications, "Draw");
    assert_eq!(draw.source, Source::Cask);
    assert_eq!(
        draw.identifiers,
        [
            Identifier::BundleId("com.acme.draw".into()),
            Identifier::Package("acme-draw".into()),
        ]
    );
    let font = find(&installed.applications, "font-acme");
    assert_eq!(font.version.as_deref(), Some("1.002"));
    assert_eq!(font.place, None);
    let notes = find(&installed.applications, "Notes");
    assert_eq!(notes.source, Source::Bundle);
}

#[test]
fn a_bundle_of_a_cask_in_another_folder_is_listed_too() {
    let machine = TestMachine::new();
    add_bundle(&machine, "opt/tools/Draw.app", "com.acme.draw");
    add_bundle(
        &machine,
        "opt/tools/Draw.app/Contents/Helper.app",
        "com.acme.helper",
    );
    let bundle = machine.root.join("opt/tools/Draw.app");
    machine.link(&format!("{CASKS}/acme-draw/2.1/Draw.app"), bundle);
    add_bundle(
        &machine,
        &format!("{CASKS}/acme-kept/1.0/Kept.app"),
        "com.acme.kept",
    );
    register(&machine, CASKS, "acme-draw", "json");
    register(&machine, CASKS, "acme-kept", "internal.json");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(list_names(&installed.applications), ["Draw", "Kept"]);
    assert_eq!(list_names(&installed.others), ["Helper"]);
}

#[test]
fn what_is_not_a_cask_is_left_out() {
    let machine = start_with_casks();
    machine.link(&format!("{CASKS}/old-name"), "acme-draw");
    std::fs::create_dir(machine.root.join(CASKS).join("acme-gone")).unwrap();
    machine.write(&format!("{CASKS}/.DS_Store"), "");
    assert_eq!(machine.list(list).applications.len(), 3);
    machine.write(&format!("{CASKS}/--zap/1.0/a"), "");
    let installed = machine.list(list);
    assert_eq!(installed.applications.len(), 3);
    assert_eq!(installed.unreadable[0].source, Some(Source::Cask));
}

#[test]
fn casks_that_cannot_be_read_are_a_doubt() {
    let mut machine = start_with_casks();
    machine.mount_a_server(&format!("{CASKS}/acme-draw"));
    let installed = machine.list(list);
    assert_eq!(installed.unreadable[0].source, Some(Source::Cask));
    assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
}

#[test]
fn a_cask_of_another_owner_is_removed_by_brew_and_not_locked() {
    let machine = TestMachine::new();
    let installed = machine.list(|machine| {
        let place = machine.root.join("Applications/Draw.app");
        let mut installed = Installed {
            applications: vec![Application {
                place: Some(place.clone()),
                locked: Some(Locked::OtherOwner),
                ..Application::new(Source::Bundle, "Draw".into())
            }],
            ..Installed::default()
        };
        let cask = Cask {
            token: "acme-draw".into(),
            version: None,
            bundles: vec![place],
            folders: Vec::new(),
        };
        tie(machine, &mut installed, cask);
        installed
    });
    assert_eq!(installed.applications[0].locked, None);
}

#[test]
fn a_cask_without_its_record_leaves_its_bundle_ordinary() {
    for other in ["acme-other.json", "acme-draw.txt"] {
        let machine = TestMachine::new();
        add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
        let bundle = machine.root.join("Applications/Draw.app");
        machine.link(&format!("{CASKS}/acme-draw/2.1/Draw.app"), bundle);
        let folder = format!("{CASKS}/acme-draw/.metadata/2.1/20260601120000.123/Casks");
        machine.write(&format!("{folder}/{other}"), "");
        let installed = machine.list(list);
        assert_eq!(installed.unreadable, []);
        assert_eq!(installed.applications.len(), 1, "{other}");
        assert_eq!(installed.applications[0].source, Source::Bundle);
    }
}

#[test]
fn a_cask_that_links_to_a_folder_owns_the_bundles_inside_it() {
    let machine = TestMachine::new();
    add_bundle(&machine, "Applications/Suite/Draw.app", "com.acme.draw");
    add_bundle(
        &machine,
        "Applications/Suite/More/Notes.app",
        "com.acme.notes",
    );
    add_bundle(&machine, "Applications/Other.app", "com.acme.other");
    let applications = machine.root.join("Applications");
    machine.link(
        &format!("{CASKS}/acme-suite/1.0/Suite"),
        applications.join("Suite"),
    );
    machine.link(
        &format!("{CASKS}/acme-suite/1.0/Applications"),
        &applications,
    );
    register(&machine, CASKS, "acme-suite", "json");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    for (name, source) in [
        ("Draw", Source::Cask),
        ("Notes", Source::Cask),
        ("Other", Source::Bundle),
    ] {
        assert_eq!(find(&installed.applications, name).source, source, "{name}");
    }
    assert_eq!(installed.applications.len(), 3);
}

#[test]
fn a_cask_whose_bundle_is_not_there_is_a_doubt() {
    let caskroom = TestMachine::new();
    caskroom.link(CASKS, "/Volumes/Gone/Caskroom");
    let bundle = TestMachine::new();
    bundle.link(
        &format!("{CASKS}/acme-draw/2.1/Draw.app"),
        "/Volumes/Gone/Draw.app",
    );
    register(&bundle, CASKS, "acme-draw", "json");
    for machine in [caskroom, bundle] {
        let installed = machine.list(list);
        assert_eq!(installed.unreadable[0].source, Some(Source::Cask));
        assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
    }
}

#[test]
fn the_folder_of_a_version_may_be_a_link() {
    let machine = TestMachine::new();
    add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
    let bundle = machine.root.join("Applications/Draw.app");
    machine.link("disk/casks/draw/Draw.app", bundle);
    let version = format!("{CASKS}/acme-draw/2.1");
    machine.link(&version, machine.root.join("disk/casks/draw"));
    register(&machine, CASKS, "acme-draw", "json");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    assert_eq!(installed.applications[0].source, Source::Cask);
}

#[test]
fn a_version_that_holds_another_disk_is_a_doubt_and_is_not_read() {
    let mut machine = TestMachine::new();
    machine.mount_a_server("disk/share");
    add_bundle(&machine, "disk/share/Far.app", "com.acme.far");
    let disk = machine.root.join("disk");
    machine.link(&format!("{CASKS}/acme-draw/2.1"), disk);
    register(&machine, CASKS, "acme-draw", "json");
    let installed = machine.list(list);
    assert_eq!(installed.applications, []);
    assert!(installed.unreadable[0].why.contains("another disk"));
}

#[test]
fn a_version_behind_a_link_that_leads_nowhere_is_a_doubt() {
    let machine = TestMachine::new();
    machine.link(&format!("{CASKS}/acme-draw/2.1"), "/Volumes/Gone/draw");
    register(&machine, CASKS, "acme-draw", "json");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable[0].source, Some(Source::Cask));
    assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
}

#[test]
fn a_link_to_a_folder_that_many_applications_share_ties_nothing() {
    for shared in [
        "Applications",
        "Applications/Utilities",
        "home/lena/Applications",
        "home/lena/Applications/Utilities",
    ] {
        for link in ["2.1/Shared", "2.1"] {
            let machine = TestMachine::new();
            add_bundle(&machine, &format!("{shared}/Other.app"), "com.acme.other");
            let link = format!("{CASKS}/acme-draw/{link}");
            machine.link(&link, machine.root.join(shared));
            register(&machine, CASKS, "acme-draw", "json");
            let installed = machine.list(list);
            let other = find(&installed.applications, "Other");
            assert_eq!(other.source, Source::Bundle, "{link} to {shared}");
        }
    }
}
