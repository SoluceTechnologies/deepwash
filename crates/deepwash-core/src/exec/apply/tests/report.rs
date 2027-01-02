use std::sync::mpsc;

use super::fake_engine::{FakeEngine, describe_object};
use super::fixtures::Workshop;
use crate::config::load;
use crate::exec::apply::free_space::add_gains;
use crate::exec::{ApplyContext, ApplyError, apply};
use crate::journal::Journal;
use crate::model::{DockerKind, Item, Selection, Size};
use crate::run_lock::lock;
use crate::safety::GateError;

#[test]
fn the_gain_of_free_space_is_unknown_when_no_volume_was_touched() {
    let workshop = Workshop::new();
    assert_eq!(workshop.apply_everything().report.free_space_gain, None);
}

#[test]
fn the_gain_of_free_space_is_measured_on_the_volumes_touched() {
    let workshop = Workshop::with_projects(&["app"]);
    assert!(workshop.apply_everything().report.free_space_gain.is_some());
}

#[test]
fn gains_of_all_volumes_add_up_and_one_unknown_volume_makes_the_total_unknown() {
    let grown = (Some(100), Some(150));
    let shrunk = (Some(80), Some(60));
    assert_eq!(add_gains([grown, shrunk].into_iter()), Some(30));
    assert_eq!(add_gains([grown, (None, Some(1))].into_iter()), None);
    assert_eq!(add_gains([grown, (Some(1), None)].into_iter()), None);
}

#[test]
fn nothing_is_removed_when_the_gate_cannot_open() {
    let workshop = Workshop::with_projects(&["app"]);
    let dirs = &workshop.home.dirs;
    std::fs::create_dir_all(&dirs.config).unwrap();
    std::fs::write(dirs.config.join("config.toml"), "keep = [").unwrap();
    let run_lock = lock(dirs).unwrap();
    let mut journal = Journal::open(dirs, &run_lock).unwrap();
    let mut selection = Selection::default();
    selection.select_all(&workshop.plan);
    let (sender, receiver) = mpsc::channel();

    let outcome = apply(
        &workshop.plan,
        &selection,
        ApplyContext {
            dirs,
            loaded: &load(dirs),
            guards: Vec::new(),
            journal: &mut journal,
            goes_on_without_journal: false,
            cancel: &workshop.cancel,
            engine: None,
            owner_tools: &workshop.owner_tools,
            events: sender,
        },
    );

    assert!(matches!(
        outcome,
        Err(ApplyError::NoGate(GateError::BrokenConfig { .. }))
    ));
    assert_eq!(receiver.iter().count(), 0);
    assert!(workshop.target("app").join("debug/app").exists());
    assert_eq!(workshop.read_journal(), "");
}

#[test]
fn an_estimate_or_an_unknown_size_is_never_reported_as_exact() {
    for (image, total) in [
        (Size::Estimated(7), Size::Estimated(107)),
        (Size::Unknown, Size::AtLeast(100)),
    ] {
        let mut workshop = Workshop::new();
        workshop.add_item(describe_object(DockerKind::Container, "web", &[]));
        workshop.add_item(Item {
            size: image,
            ..describe_object(DockerKind::Image, "sha256:1", &[])
        });
        let applied = workshop.apply_with_engine(&FakeEngine::default());
        assert_eq!(applied.outcomes["sha256:1"].1, image);
        assert_eq!(applied.report.freed, total);
    }
}
