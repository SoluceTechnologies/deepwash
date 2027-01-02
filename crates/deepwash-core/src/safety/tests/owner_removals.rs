use std::sync::Arc;

use super::fixtures::{AgreeingGuard, GateOptions, TemporaryHome, describe_command};
use crate::model::{Item, OwnerCommand, Target, Tool};
use crate::safety::{Gate, Refusal};

fn describe(command: OwnerCommand, packages: &[&str]) -> Item {
    let target = Target::Owner {
        command,
        command_line: vec!["sudo".into(), "/usr/bin/apt-get".into()],
        passed_on: Vec::new(),
        extra: packages.iter().map(ToString::to_string).collect(),
        place: None,
        also_changes: Vec::new(),
        shown: Some("draw 1.0".into()),
    };
    Item {
        tool: Tool::Uninstall,
        ..describe_command(target)
    }
}

fn open_gate(home: &TemporaryHome, options: GateOptions) -> Gate {
    let gate = home.build_gate(options);
    let gate = gate.with_guard(Tool::Uninstall, Arc::new(AgreeingGuard));
    gate.with_guard(Tool::Clean, Arc::new(AgreeingGuard))
}

fn check(item: &Item) -> Result<(), Refusal> {
    let gate = open_gate(&TemporaryHome::new(), GateOptions::default());
    gate.check_owner(item).map(drop)
}

#[cfg(target_os = "linux")]
#[test]
fn a_removal_without_a_folder_is_cleared_by_its_packages() {
    let item = describe(OwnerCommand::AptRemove, &["draw:native", "draw-data"]);
    let gate = open_gate(&TemporaryHome::new(), GateOptions::default());
    assert_eq!(*gate.check_owner(&item).unwrap().target(), item.target);
}

#[test]
fn a_removal_that_does_not_say_what_goes_is_refused() {
    let whole = describe(OwnerCommand::AptRemove, &["draw:native"]);
    let change = |change: &dyn Fn(&mut Item)| {
        let mut item = whole.clone();
        change(&mut item);
        item
    };
    let change_target = |act: fn(&mut Option<String>, &mut Vec<String>, &mut Option<_>)| {
        change(&|item| {
            if let Target::Owner {
                shown,
                extra,
                place,
                ..
            } = &mut item.target
            {
                act(shown, extra, place);
            }
        })
    };
    for item in [
        change_target(|shown, _, _| *shown = None),
        change_target(|shown, _, _| *shown = Some(String::new())),
        change_target(|_, packages, _| packages.clear()),
        change_target(|_, packages, _| packages.push("--purge".into())),
        change_target(|_, _, place| *place = Some(std::path::PathBuf::from("/usr"))),
        change(&|item| item.tool = Tool::Clean),
        describe(OwnerCommand::BrewUninstallCask, &["draw"]),
    ] {
        let refusal = check(&item).unwrap_err();
        assert!(matches!(refusal, Refusal::WrongTarget { .. }), "{refusal}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn the_gate_itself_refuses_a_package_that_the_computer_needs() {
    for packages in [
        ["gdm3:native", "draw"],
        ["draw:native", "sudo"],
        ["draw:native", "network-manager:i386"],
    ] {
        let refusal = check(&describe(OwnerCommand::AptRemove, &packages)).unwrap_err();
        assert!(
            matches!(refusal, Refusal::NeededPackage { .. }),
            "{refusal}"
        );
    }
}

#[test]
fn a_removal_needs_its_own_guard_and_no_sandbox() {
    let home = TemporaryHome::new();
    let mut item = describe(OwnerCommand::AptRemove, &["draw:native"]);
    if let Target::Owner { command_line, .. } = &mut item.target {
        let outside = std::env::current_exe().unwrap();
        *command_line = vec![outside.to_str().unwrap().into()];
    }
    let gate = home.build_gate(GateOptions::default());
    let gate = gate.with_guard(Tool::Clean, Arc::new(AgreeingGuard));
    assert!(gate.check_owner(&item).is_err());
    let sandbox = home.outer_folder().to_path_buf();
    let gate = open_gate(
        &home,
        GateOptions {
            sandbox: Some(sandbox.as_os_str()),
            ..GateOptions::default()
        },
    );
    let refusal = gate.check_owner(&item).unwrap_err();
    assert!(
        matches!(refusal, Refusal::OutsideSandbox { .. }),
        "{refusal}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_kept_folder_that_a_removal_changes_too_stops_it() {
    let home = TemporaryHome::new();
    let data = home.create_folder("snap/draw");
    let mut item = describe(OwnerCommand::SnapRemove, &["draw"]);
    if let Target::Owner { also_changes, .. } = &mut item.target {
        also_changes.push(data.clone());
    }
    let gate = open_gate(&home, GateOptions::default());
    assert!(gate.check_owner(&item).is_ok());
    let gate = open_gate(
        &home,
        GateOptions {
            keep: vec![data.join("common")],
            ..GateOptions::default()
        },
    );
    let refusal = gate.check_owner(&item).unwrap_err();
    assert!(matches!(refusal, Refusal::Kept { .. }), "{refusal}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_removal_in_the_sandbox_never_names_an_installation_outside() {
    let home = TemporaryHome::new();
    let sandbox = home.outer_folder().to_path_buf();
    let gate = open_gate(
        &home,
        GateOptions {
            sandbox: Some(sandbox.as_os_str()),
            ..GateOptions::default()
        },
    );
    let program = home.create_file("bin/flatpak").display().to_string();
    let inside = home.create_folder("flatpak").display().to_string();
    let check = |installation: &str| {
        let packages = ["org.acme.Draw/x86_64/stable", installation];
        let mut item = describe(OwnerCommand::FlatpakUninstallOfTheUser, &packages);
        if let Target::Owner { command_line, .. } = &mut item.target {
            *command_line = vec![program.clone()];
        }
        gate.check_owner(&item).map(drop)
    };
    check(&inside).unwrap();
    let refusal = check("/var/lib/flatpak").unwrap_err();
    assert!(
        matches!(refusal, Refusal::OutsideSandbox { .. }),
        "{refusal}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_protected_folder_that_is_not_there_stops_no_removal() {
    let home = TemporaryHome::new();
    let data = home.dirs.home.join("snap").join("chromium");
    let mut item = describe(OwnerCommand::SnapRemove, &["chromium"]);
    if let Target::Owner { also_changes, .. } = &mut item.target {
        also_changes.push(data);
    }
    let gate = open_gate(&home, GateOptions::default());
    assert!(gate.check_owner(&item).is_ok());
    home.create_file("snap/chromium/common/profile");
    assert!(gate.check_owner(&item).is_err());
}
