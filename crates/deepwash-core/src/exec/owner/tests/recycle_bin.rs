use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::exec::owner::{OwnerError, OwnerFolders, OwnerTools, run_owner_command};
use crate::model::{CancelToken, OwnerCommand, Tool};
use crate::platform::{Dirs, Mounts, find_recycle_bin, measure_recycle_bin, resolve_path};
use crate::safety::System;
use crate::safety::tests::fixtures::{
    AgreeingGuard, GateOptions, TemporaryHome, describe_command, report_not_run,
};
use crate::scan::Walker;

const MAY_USE_IT: &str = "DEEPWASH_TEST_REAL_TRASH";
const THROW_AWAY: &str = "Add-Type -AssemblyName Microsoft.VisualBasic; \
    [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile(\
    $env:DEEPWASH_TEST_FILE, 'OnlyErrorDialogs', 'SendToRecycleBin')";

fn throw_away(file: &Path) {
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", THROW_AWAY])
        .env("DEEPWASH_TEST_FILE", file)
        .status();
    assert!(status.unwrap().success() && !file.exists());
}

#[test]
fn the_recycle_bin_is_offered_with_its_size_and_emptied_only_as_it_was_shown() {
    if std::env::var_os(MAY_USE_IT).is_none() {
        return report_not_run("the real Recycle Bin is emptied only where the tests may");
    }
    let dirs = Dirs::from_env().unwrap();
    let folders = OwnerFolders {
        home: &dirs.home,
        local_data: &dirs.home,
        only_entry: None,
    };
    let tools = OwnerTools::of_this_computer();
    let offer = || {
        let cancel = CancelToken::new();
        tools.offer(OwnerCommand::RecycleBin, System::Windows, &folders, &cancel)
    };
    let home = TemporaryHome::new();
    let create = |name: &str| {
        let file = home.create_file(&format!("Downloads/{name}"));
        resolve_path(&file).unwrap()
    };
    throw_away(&create("first.txt"));
    let shown = offer().unwrap().remove(0);
    assert!(shown.known_size.unwrap().known_bytes() >= 7);
    let gate = home.build_gate(GateOptions::default());
    let gate = gate.with_guard(Tool::Clean, Arc::new(AgreeingGuard));
    let walker = Walker::new(Some(1), Arc::new(Mounts::load().unwrap())).unwrap();
    let run = |target| {
        let cleared = gate.check_owner(&describe_command(target)).unwrap();
        run_owner_command(cleared, &tools, &walker, &CancelToken::new()).map(|ran| ran.freed)
    };
    throw_away(&create("second.txt"));
    let refused = run(shown.target).unwrap_err();
    assert!(matches!(refused, OwnerError::Changed), "{refused}");
    let freed = run(offer().unwrap().remove(0).target).unwrap();
    assert!(freed.known_bytes() >= 14);
    let bin = find_recycle_bin(&dirs.home).unwrap();
    assert!(fs::metadata(&bin).unwrap().is_dir());
    assert_eq!(measure_recycle_bin(bin.parent().unwrap()).unwrap().items, 0);
    assert!(offer().is_err());
}
