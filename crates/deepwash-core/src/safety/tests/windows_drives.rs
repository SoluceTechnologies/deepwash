use std::path::Path;

use super::fixtures::{choose_home, plan_protection};
use super::hostile_file::read_hostile_paths;
use crate::safety::protected::ProtectedPaths;
use crate::safety::system::System;

fn plan() -> ProtectedPaths {
    plan_protection(System::Linux, choose_home(System::Linux))
}

fn is_refused(protection: &ProtectedPaths, path: &str) -> bool {
    protection.check_path(Path::new(path)).is_err()
}

#[test]
fn every_protected_place_of_windows_is_protected_from_linux_on_every_drive() {
    let protection = plan();
    let mut checked_paths = 0;
    for hostile in read_hostile_paths() {
        if hostile.system != System::Windows || hostile.reason != "protected" {
            continue;
        }
        for profile in ["me", "Jane Doe"] {
            let home = format!(r"C:\Users\{profile}");
            let path = hostile.build_path_below(&home).display().to_string();
            let Some(below_drive) = path.to_lowercase().starts_with("c:").then(|| &path[2..])
            else {
                continue;
            };
            for drive in ['c', 'd', 'z'] {
                let mounted = format!("/mnt/{drive}{}", below_drive.replace('\\', "/"));
                assert!(is_refused(&protection, &mounted), "{mounted}");
                checked_paths += 1;
            }
        }
    }
    assert!(checked_paths > 200);
}

#[test]
fn projects_on_a_windows_drive_stay_usable() {
    let protection = plan();
    for path in [
        "/mnt/c/Users/me/projects/app/target",
        "/mnt/c/Users/me/source/repos/app/node_modules",
        "/mnt/c/Users/me/AppData/Local/npm-cache",
        "/mnt/d/app/target",
        "/mnt/d/target",
        "/mnt/disk/Users/me",
        "/mnt/disk/Windows/target",
        "/data/mnt/c/Windows/target",
    ] {
        assert!(!is_refused(&protection, path), "{path}");
    }
}
