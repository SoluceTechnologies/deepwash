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
    machine.write(&format!("{CASKS}/acme-draw/.metadata/2.1/a.json"), "");
    machine.write("usr/local/Caskroom/font-acme/1.002/Acme.ttf", "");
    machine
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
        };
        tie(machine, &mut installed, cask);
        installed
    });
    assert_eq!(installed.applications[0].locked, None);
}
