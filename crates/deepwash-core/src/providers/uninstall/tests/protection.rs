use super::fixtures::{TestHome, list_all, list_one, make_snap, make_store_application};
use crate::applications::Application;
use crate::safety::tests::fixtures::GateOptions;
use crate::safety::{Refusal, System};

pub fn check_that_it_stays(system: System, application: &Application, place: &str) {
    let home = TestHome::with(&[&format!("{place}/file")]);
    let installed = list_one(application);
    let leftovers = home.find(system, application, &installed);
    assert_eq!(leftovers.found, [], "{place}");
    let reasons = home.read_reasons(&leftovers);
    assert!(reasons[0].1.contains("never removes"), "{reasons:?}");
}

#[test]
fn a_protected_store_application_stays() {
    let family = "Mozilla.Firefox_n80bbvh6b1yt2";
    let place = format!("AppData/Local/Packages/{family}");
    check_that_it_stays(System::Windows, &make_store_application(family), &place);
}

#[test]
fn a_kept_place_is_refused_by_the_gate_as_for_every_provider() {
    let home = TestHome::with(&["snap/draw/file", "snap/notes/file"]);
    let gate = home.home.build_gate(GateOptions {
        keep: vec![home.home.path("snap/draw/file")],
        ..GateOptions::default()
    });
    let installed = list_all(&[make_snap("draw"), make_snap("notes")]);
    for (application, is_kept) in installed.applications.iter().zip([true, false]) {
        let leftovers = home.find(System::Linux, application, &installed);
        let item = home.home.describe(&leftovers.found[0].path);
        let answer = gate.check(&item);
        assert_eq!(matches!(answer, Err(Refusal::Kept { .. })), is_kept);
        assert_eq!(answer.is_err(), is_kept);
    }
}
