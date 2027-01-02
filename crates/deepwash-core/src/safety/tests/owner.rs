use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::fixtures::{
    AgreeingGuard, GateOptions, TemporaryHome, describe_command, describe_engine_object,
    link_to_folder,
};
use crate::exec::{Emptied, find_owner_row};
use crate::model::{DockerKind, Item, OwnerCommand, State, Target, Tool};
use crate::safety::{Gate, Refusal, System};

fn write_a_real_program() -> String {
    let program = std::env::current_exe().unwrap();
    program.to_str().unwrap().into()
}

pub struct Command {
    pub home: TemporaryHome,
    pub place: PathBuf,
    pub also: PathBuf,
}

impl Command {
    pub fn new() -> Self {
        let home = TemporaryHome::new();
        Self {
            place: home.create_folder(".cache/uv"),
            also: home.path(".local/also/changed"),
            home,
        }
    }

    pub fn describe(&self) -> Item {
        describe_command(Target::Owner {
            command: OwnerCommand::UvCacheClean,
            command_line: vec![write_a_real_program(), "cache".into(), "clean".into()],
            passed_on: Vec::new(),
            extra: Vec::new(),
            place: Some(self.place.clone()),
            also_changes: vec![self.also.clone()],
            shown: None,
        })
    }

    pub fn open_gate(&self, options: GateOptions) -> Gate {
        let gate = self.home.build_gate(options);
        gate.with_guard(Tool::Clean, Arc::new(AgreeingGuard))
    }

    pub fn check_keeping(&self, kept: &Path) -> Result<(), Refusal> {
        let gate = self.open_gate(GateOptions {
            keep: vec![kept.to_path_buf()],
            ..GateOptions::default()
        });
        gate.check_owner(&self.describe()).map(|_| ())
    }
}

#[test]
fn a_command_is_cleared_with_its_own_target() {
    let command = Command::new();
    let gate = command.open_gate(GateOptions::default());
    let item = command.describe();
    assert_eq!(*gate.check_owner(&item).unwrap().target(), item.target);
}

#[test]
fn a_kept_folder_stops_a_command_in_both_directions() {
    let command = Command::new();
    command.check_keeping(&command.home.path("other")).unwrap();
    for folder in [&command.place, &command.also] {
        let inside = folder.join("archive");
        std::fs::create_dir_all(&inside).unwrap();
        for kept in [folder.as_path(), folder.parent().unwrap(), &inside] {
            let refusal = command.check_keeping(kept).unwrap_err();
            assert!(matches!(refusal, Refusal::Kept { .. }), "{refusal}");
        }
    }
}

#[test]
fn a_folder_that_a_command_may_also_change_need_not_exist() {
    let command = Command::new();
    assert!(!command.also.exists());
    let kept = command.home.create_folder("kept");
    command.check_keeping(&kept).unwrap();
}

#[test]
fn in_the_sandbox_a_command_passes_only_when_all_of_it_is_inside() {
    let command = Command::new();
    let sandbox = command.home.outer_folder().to_path_buf();
    let gate = command.open_gate(GateOptions {
        sandbox: Some(sandbox.as_os_str()),
        ..GateOptions::default()
    });
    let program = command.home.create_folder("programs").join("uv");
    std::fs::write(&program, "").unwrap();
    let describe = |program: &Path, folder: &Path, changed: &Path| {
        let mut item = command.describe();
        let Target::Owner {
            command_line,
            place,
            also_changes,
            ..
        } = &mut item.target
        else {
            unreachable!()
        };
        *command_line = vec!["sudo".into(), program.to_str().unwrap().into()];
        *place = Some(folder.to_path_buf());
        *also_changes = vec![changed.to_path_buf()];
        item
    };
    let inside = describe(&program, &command.place, &command.also);
    assert!(gate.check_owner(&inside).is_ok());
    let outside = std::env::temp_dir();
    let real_program = std::env::current_exe().unwrap();
    for item in [
        describe(&real_program, &command.place, &command.also),
        describe(&program, &outside, &command.also),
        describe(&program, &command.place, &outside.join("missing")),
    ] {
        let refusal = gate.check_owner(&item).unwrap_err();
        assert!(
            matches!(refusal, Refusal::OutsideSandbox { .. }),
            "{refusal}"
        );
    }
}

#[cfg(unix)]
#[test]
fn in_the_sandbox_a_link_to_a_real_program_is_refused() {
    let command = Command::new();
    let sandbox = command.home.outer_folder().to_path_buf();
    let gate = command.open_gate(GateOptions {
        sandbox: Some(sandbox.as_os_str()),
        ..GateOptions::default()
    });
    let link = command.home.create_folder("programs").join("uv");
    std::os::unix::fs::symlink(std::env::current_exe().unwrap(), &link).unwrap();
    let mut item = command.describe();
    if let Target::Owner { command_line, .. } = &mut item.target {
        *command_line = vec![link.to_str().unwrap().into()];
    }
    let refusal = gate.check_owner(&item).unwrap_err();
    assert!(
        matches!(refusal, Refusal::OutsideSandbox { .. }),
        "{refusal}"
    );
}

#[test]
fn a_command_goes_in_the_sandbox_only_with_its_program_and_all_its_folders() {
    let command = Command::new();
    let sandbox = command.home.outer_folder().to_path_buf();
    let gate = command.open_gate(GateOptions {
        sandbox: Some(sandbox.as_os_str()),
        ..GateOptions::default()
    });
    let inside = command.home.create_file("bin/uv").display().to_string();
    let with = |words: &[&str]| {
        let mut item = command.describe();
        if let Target::Owner { command_line, .. } = &mut item.target {
            *command_line = words.iter().map(ToString::to_string).collect();
        }
        item
    };
    for words in [&[inside.as_str(), "clean"][..], &["sudo", "-H", &inside]] {
        gate.check_owner(&with(words)).map(|_| ()).unwrap();
    }
    let outside = std::env::temp_dir();
    let elsewhere = outside.join("uv").display().to_string();
    for words in [&["uv"][..], &[]] {
        let refusal = gate.check_owner(&with(words)).unwrap_err();
        assert!(matches!(refusal, Refusal::WrongTarget { .. }), "{refusal}");
    }
    for words in [&[elsewhere.as_str(), &inside][..], &["sudo", &elsewhere]] {
        let refusal = gate.check_owner(&with(words)).unwrap_err();
        assert!(
            matches!(refusal, Refusal::OutsideSandbox { .. }),
            "{refusal}"
        );
    }
    for is_place in [true, false] {
        let mut item = with(&[&inside]);
        if let Target::Owner {
            place,
            also_changes,
            ..
        } = &mut item.target
        {
            if is_place {
                *place = Some(outside.clone());
            } else {
                also_changes.push(outside.clone());
            }
        }
        let refusal = gate.check_owner(&item).unwrap_err();
        assert!(
            matches!(refusal, Refusal::OutsideSandbox { .. }),
            "{refusal}"
        );
    }
}

#[test]
fn a_link_in_the_sandbox_to_a_program_or_a_folder_outside_is_refused() {
    let (command, computer) = (Command::new(), TemporaryHome::new());
    let sandbox = command.home.outer_folder().to_path_buf();
    let gate = command.open_gate(GateOptions {
        sandbox: Some(sandbox.as_os_str()),
        ..GateOptions::default()
    });
    computer.create_file("bin/uv");
    let inside = command.home.create_file("own/uv");
    let link = command.home.path("linked");
    link_to_folder(&computer.path("bin"), &link);
    let describe = |program: &Path, changed: &Path| {
        let mut item = command.describe();
        if let Target::Owner {
            command_line,
            also_changes,
            ..
        } = &mut item.target
        {
            *command_line = vec![program.display().to_string()];
            *also_changes = vec![changed.to_path_buf()];
        }
        item
    };
    let accepted = gate.check_owner(&describe(&inside, &command.also));
    accepted.map(|_| ()).unwrap();
    for item in [
        describe(&link.join("uv"), &command.also),
        describe(&inside, &link),
        describe(&inside, &link.join("missing")),
    ] {
        let refusal = gate.check_owner(&item).unwrap_err();
        assert!(
            matches!(refusal, Refusal::OutsideSandbox { .. }),
            "{refusal}"
        );
    }
    std::fs::remove_file(computer.path("bin/uv")).unwrap();
    std::fs::remove_dir(computer.path("bin")).unwrap();
    for folder in [link.clone(), link.join("missing"), link.join("a/b")] {
        let refusal = gate.check_owner(&describe(&inside, &folder)).unwrap_err();
        assert!(
            matches!(&refusal, Refusal::Gone { path } if *path == link),
            "{refusal}"
        );
    }
}

#[test]
fn a_command_is_refused_without_its_folder() {
    let command = Command::new();
    std::fs::remove_dir(&command.place).unwrap();
    let gate = command.open_gate(GateOptions::default());
    let refusal = gate.check_owner(&command.describe()).unwrap_err();
    assert!(matches!(refusal, Refusal::Gone { .. }), "{refusal}");
}

#[test]
fn a_command_needs_a_guard_and_must_be_available() {
    let command = Command::new();
    let gate = command.home.build_gate(GateOptions::default());
    let refusal = gate.check_owner(&command.describe()).unwrap_err();
    assert!(matches!(refusal, Refusal::NoGuard { .. }), "{refusal}");
    let gate = command.open_gate(GateOptions::default());
    let item = Item {
        state: State::Skipped("uv is running".into()),
        ..command.describe()
    };
    let refusal = gate.check_owner(&item).unwrap_err();
    assert!(matches!(refusal, Refusal::NotAvailable { .. }), "{refusal}");
}

#[test]
fn a_command_and_another_item_are_never_cleared_by_the_check_of_the_other() {
    let command = Command::new();
    let gate = command.open_gate(GateOptions::default());
    let refusal = gate.check(&command.describe()).unwrap_err();
    assert!(matches!(refusal, Refusal::WrongTarget { .. }), "{refusal}");
    for other in [
        command.home.describe(&command.place),
        describe_engine_object(DockerKind::Volume),
    ] {
        let refusal = gate.check_owner(&other).unwrap_err();
        assert!(matches!(refusal, Refusal::WrongTarget { .. }), "{refusal}");
    }
}

#[test]
fn only_a_row_that_is_about_no_folder_passes_without_one() {
    let command = Command::new();
    let gate = command.home.build_gate(GateOptions::default());
    let tools = [Tool::Clean, Tool::Uninstall, Tool::Optimize];
    let gate = tools.into_iter().fold(gate, |gate, tool| {
        gate.with_guard(tool, Arc::new(AgreeingGuard))
    });
    let commands = OwnerCommand::CLEANING.into_iter();
    let commands = commands.chain(OwnerCommand::UPKEEP);
    for owner_command in commands.chain(OwnerCommand::UNINSTALLING) {
        let describe = |also_changes| Item {
            tool: owner_command.belongs_to(),
            ..describe_command(Target::Owner {
                command: owner_command,
                command_line: vec!["/usr/bin/tool".into()],
                passed_on: Vec::new(),
                extra: Vec::new(),
                place: None,
                also_changes,
                shown: None,
            })
        };
        let row = find_owner_row(owner_command, System::CURRENT);
        let is_a_task = owner_command.belongs_to() == Tool::Optimize;
        let is_about_none = is_a_task && row.is_some_and(|row| row.empties == Emptied::Nothing);
        let answer = gate.check_owner(&describe(Vec::new()));
        assert_eq!(answer.is_ok(), is_about_none, "{owner_command:?}");
        let answer = gate.check_owner(&describe(vec![command.also.clone()]));
        assert!(
            matches!(
                answer,
                Err(Refusal::NoFolder { .. } | Refusal::WrongTarget { .. })
            ),
            "{answer:?}"
        );
    }
}
