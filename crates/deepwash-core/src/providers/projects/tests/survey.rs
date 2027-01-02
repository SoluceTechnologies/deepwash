use std::sync::mpsc;

use super::fixtures::Workshop;
use crate::model::CancelToken;
use crate::platform::metadata;
use crate::providers::projects::candidate::Candidate;
use crate::providers::projects::folder_listing::list_folder;
use crate::providers::projects::git::{GitAnswer, ask_git};
use crate::providers::projects::objection::{Objection, find_objection_on_disk};
use crate::providers::projects::place::Place;
use crate::providers::projects::rule_table::RULES;
use crate::providers::projects::survey::Survey;
use crate::safety::tests::fixtures::create_mount_table;

#[test]
fn a_folder_reached_by_two_paths_is_reported_once() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    let mounts = create_mount_table(&[]);
    let listing = list_folder(&workshop.path("app"), &mounts).unwrap();
    let (sender, batches) = mpsc::channel();
    let place = Place::start(&workshop.path(""), None, sender, mounts);
    let survey = Survey::new(&workshop.home, Vec::new(), &[]);
    for path in [workshop.path("app"), workshop.path("same-folder-elsewhere")] {
        survey.visit(&path, &listing, &place);
    }
    drop(place);
    assert_eq!(batches.iter().count(), 1);
}

#[test]
fn a_folder_of_another_user_is_refused() {
    let workshop = Workshop::new();
    workshop.write("app/target/output");
    let mut candidate = describe_candidate(&workshop, "app/target");
    candidate.meta.owner_is_me = Some(false);
    assert_eq!(
        find_objection_on_disk(&candidate, &create_mount_table(&[])),
        Some(Objection::OtherOwner)
    );
}

#[test]
fn git_cannot_vouch_for_a_folder_outside_the_repository() {
    let workshop = Workshop::new();
    workshop.write("app/target/output");
    workshop.write("elsewhere/README.md");
    workshop.start_repository("elsewhere", "");
    let candidate = describe_candidate(&workshop, "app/target");
    let answers = ask_git(
        Some(&workshop.path("elsewhere")),
        &[candidate],
        &create_mount_table(&[]),
        &CancelToken::new(),
    );
    assert!(
        matches!(answers[..], [GitAnswer::Unknown(_)]),
        "{answers:?}"
    );
}

fn describe_candidate(workshop: &Workshop, relative: &str) -> Candidate {
    let path = workshop.path(relative);
    let meta = metadata(&path).unwrap();
    let batches = mpsc::channel().0;
    let place = Place::start(&workshop.home, None, batches, create_mount_table(&[]));
    Candidate::new(path, meta, &RULES[0], &[], &place)
}
