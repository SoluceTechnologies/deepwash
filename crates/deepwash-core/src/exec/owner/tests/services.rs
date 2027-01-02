use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

use tempfile::TempDir;

use crate::exec::owner::{OwnerError, OwnerFolders, OwnerTools, Wanted, run_owner_command};
use crate::model::{CancelToken, Item, OwnerCommand, Size, Tool};
use crate::safety::System;
use crate::safety::tests::fixtures::{
    AgreeingGuard, TemporaryHome, create_mount_table, describe_command,
};
use crate::scan::Walker;

fn stop_a_service_with(script: &str) -> Result<Size, OwnerError> {
    let system = TempDir::new().unwrap();
    let programs = system.path().join("user-bin");
    fs::create_dir(&programs).unwrap();
    let program = programs.join("launchctl");
    fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
    let tools = OwnerTools::in_folder(system.path());
    let wanted = Wanted {
        name: "gui/501/com.acme.made-up".into(),
        installation: None,
        what_is_known: Some("made-up".into()),
    };
    let home = TemporaryHome::new();
    let folders = OwnerFolders {
        home: &home.dirs.home,
        local_data: &home.dirs.home,
        only_entry: None,
    };
    let command = (OwnerCommand::LaunchctlBootout, System::MacOs);
    let offer = tools.offer_removal(command, &wanted, &folders, &CancelToken::new());
    let item = Item {
        tool: Tool::Uninstall,
        ..describe_command(offer.unwrap().target)
    };
    let gate = home
        .open_gate()
        .with_guard(Tool::Uninstall, Arc::new(AgreeingGuard));
    let cleared = gate.check_owner(&item).unwrap();
    let walker = Walker::new(Some(1), create_mount_table(&[])).unwrap();
    run_owner_command(cleared, &tools, &walker, &CancelToken::new()).map(|ran| ran.freed)
}

#[test]
fn a_service_that_is_stopped_or_not_loaded_holds_nothing_back() {
    let checks = "[ \"$*\" = 'bootout gui/501/com.acme.made-up' ] || exit 64";
    for code in [0, 3, 36, 113] {
        let stopped = stop_a_service_with(&format!("{checks}; exit {code}"));
        assert!(stopped.is_ok(), "{code}: {stopped:?}");
    }
}

#[test]
fn a_service_that_goes_on_is_a_failure() {
    for code in [1, 5, 125] {
        let failure = stop_a_service_with(&format!("exit {code}")).unwrap_err();
        assert!(matches!(failure, OwnerError::Failed { .. }), "{failure}");
    }
}
