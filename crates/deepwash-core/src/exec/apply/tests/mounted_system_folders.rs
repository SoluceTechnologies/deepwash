use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::namespace::{may_mount, mount, unmount};
use crate::model::{Item, OwnerCommand, Target, Tool};
use crate::safety::Refusal;
use crate::safety::tests::fixtures::{AgreeingGuard, GateOptions, TemporaryHome, describe_command};

const ARCHIVES: &str = "/var/cache/apt/archives";

fn describe_apt() -> Item {
    describe_command(Target::Owner {
        command: OwnerCommand::AptClean,
        command_line: vec!["/usr/bin/apt-get".into(), "clean".into()],
        passed_on: Vec::new(),
        extra: Vec::new(),
        place: Some(ARCHIVES.into()),
        also_changes: Vec::new(),
        shown: None,
    })
}

#[test]
fn a_system_folder_that_shows_another_folder_keeps_its_command() {
    if !may_mount(
        module_path!(),
        "a_system_folder_that_shows_another_folder_keeps_its_command",
    ) {
        return;
    }
    let home = TemporaryHome::new();
    let archives = Path::new(ARCHIVES);
    let cache = home.create_folder("made-up/cache");
    fs::create_dir_all(cache.join("apt/archives")).unwrap();
    mount(&cache, Path::new("/var/cache"));
    let options = GateOptions {
        reads_real_mounts: true,
        ..GateOptions::default()
    };
    let gate = home.build_gate(options);
    let gate = gate.with_guard(Tool::Clean, Arc::new(AgreeingGuard));
    let _ = gate.check_owner(&describe_apt()).unwrap();
    let documents = home.create_folder("Documents");
    mount(&documents, archives);
    let refusal = gate.check_owner(&describe_apt()).unwrap_err();
    assert!(
        matches!(&refusal, Refusal::ShowsAnotherFolder { folder, .. } if *folder == documents),
        "{refusal}"
    );
    unmount(archives);
    mount(archives, archives);
    let _ = gate.check_owner(&describe_apt()).unwrap();
}
