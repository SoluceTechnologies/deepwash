use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::fixtures::{AgreeingGuard, GateOptions, TemporaryHome, describe_folder, link_to_folder};
use crate::model::{Item, Target, Tool};
use crate::safety::{Guard, Refusal};

pub struct ObjectingGuard;

impl Guard for ObjectingGuard {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Err("a build is running".into())
    }
}

#[derive(Default)]
struct RecordingGuard(Mutex<Vec<PathBuf>>);

impl Guard for RecordingGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        if let Target::Path { path, .. } = &item.target {
            self.0.lock().unwrap().push(path.clone());
        }
        Ok(())
    }
}

#[test]
fn a_path_without_a_guard_is_refused() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let gate = home
        .build_unguarded_gate(GateOptions::default())
        .ok()
        .unwrap()
        .with_guard(Tool::Docker, Arc::new(AgreeingGuard));
    assert!(matches!(
        gate.check(&home.describe(&folder)),
        Err(Refusal::NoGuard { .. })
    ));
}

#[test]
fn every_guard_of_the_tool_must_agree() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let item = home.describe(&folder);
    let gate = home
        .open_gate()
        .with_guard(Tool::Purge, Arc::new(ObjectingGuard))
        .with_guard(Tool::Purge, Arc::new(AgreeingGuard));
    let refusal = gate.check(&item).unwrap_err();
    assert!(matches!(&refusal, Refusal::Guard { reason, .. } if reason == "a build is running"));

    let gate = home
        .open_gate()
        .with_guard(Tool::Docker, Arc::new(ObjectingGuard));
    assert!(gate.check(&item).is_ok());
}

#[test]
fn guards_look_at_the_real_location() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("work/app/target");
    home.create_folder("projects");
    let link = home.path("projects/app");
    link_to_folder(&home.path("work/app"), &link);
    let guard = Arc::new(RecordingGuard::default());
    let gate = home.open_gate().with_guard(Tool::Purge, guard.clone());
    assert!(
        gate.check(&describe_folder(&link.join("target"), &link))
            .is_ok()
    );
    assert_eq!(*guard.0.lock().unwrap(), [folder]);
}
