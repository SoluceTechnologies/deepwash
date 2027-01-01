use super::add_bundle;
use crate::applications::macos::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Identifier, Source};
use crate::exec::CASKS;

const ANSWER: &str =
    include_str!("../../../../tests/fixtures/applications/brew-from-its-source-list-casks.txt");

fn start_with_casks() -> TestMachine {
    let machine = TestMachine::new();
    add_bundle(&machine, "Applications/Draw.app", "com.acme.draw");
    add_bundle(&machine, "Applications/Notes.app", "com.acme.notes");
    let bundle = machine.root.join("Applications/Draw.app");
    machine.link("opt/homebrew/Caskroom/acme-draw/2.1/Draw.app", bundle);
    machine
}

#[test]
fn a_cask_is_tied_to_the_bundle_that_its_folder_links_to() {
    let mut machine = start_with_casks();
    machine.answer(&CASKS, ANSWER);
    let installed = machine.list(list);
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
fn casks_that_nobody_can_list_make_the_list_incomplete() {
    let without_brew = start_with_casks();
    let mut failing = start_with_casks();
    failing.fail(&CASKS);
    for machine in [without_brew, failing] {
        let installed = machine.list(list);
        assert_eq!(installed.unreadable.len(), 1);
        assert_eq!(installed.unreadable[0].source, Some(Source::Cask));
        assert_eq!(installed.applications.len(), 2);
    }
}

#[test]
fn a_token_with_the_form_of_an_option_is_left_out() {
    let mut machine = TestMachine::new();
    machine.answer(&CASKS, "--zap 1.0\nacme/../draw 1\nfont-acme 1.002\n");
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["font-acme"]);
    assert!(!installed.is_complete());
}
