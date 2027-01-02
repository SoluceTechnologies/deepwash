use std::os::unix::fs::symlink;

use super::workshop::{SharedCaches, row, set_mode};
use crate::exec::owner::entries::own_program::is_on_one_of_these_disks;

#[test]
fn the_running_program_is_started_from_a_folder_of_the_administrator_only() {
    let caches = SharedCaches::new();
    caches.plant("tool");
    let program = caches.system.in_root("usr/local/bin/deepwash");
    assert_eq!(
        caches.tools().find_own_program(row()),
        Some(program.clone())
    );
    assert_eq!(caches.tools().explain_own_program(row()), None);
    for changeable in [program.as_path(), program.parent().unwrap()] {
        set_mode(changeable, 0o775);
        let tools = caches.tools();
        assert_eq!(tools.find_own_program(row()), None);
        let reason = tools.explain_own_program(row()).unwrap();
        let expected = format!(
            "'{}' is not started as the administrator, because another account can change '{}'",
            program.display(),
            changeable.display()
        );
        assert!(reason.starts_with(&expected), "{reason}");
        set_mode(changeable, 0o755);
    }
}

#[test]
fn a_program_in_the_home_or_behind_a_link_of_the_account_is_not_started() {
    let caches = SharedCaches::new();
    caches.plant("tool");
    let of_the_account = caches.system.in_home(".cargo/bin/deepwash");
    std::fs::create_dir_all(of_the_account.parent().unwrap()).unwrap();
    symlink(
        caches.system.in_root("usr/local/bin/deepwash"),
        &of_the_account,
    )
    .unwrap();
    let mut tools = caches.tools();
    tools.own_program = Some(of_the_account);
    assert_eq!(tools.find_own_program(row()), None);
    assert!(tools.explain_own_program(row()).is_some());
}

#[test]
fn nothing_is_said_about_the_program_when_nothing_could_go() {
    let caches = SharedCaches::new();
    let program = caches.system.in_root("usr/local/bin/deepwash");
    set_mode(&program, 0o775);
    assert_eq!(caches.tools().explain_own_program(row()), None);
}

#[cfg(target_os = "linux")]
#[test]
fn a_program_on_another_disk_than_the_system_is_not_started() {
    let caches = SharedCaches::new();
    let disks = [caches.system.in_root("usr"), caches.place.clone()];
    let program = caches.system.in_root("usr/local/bin/deepwash");
    assert!(is_on_one_of_these_disks(&program, &disks));
    for elsewhere in ["/proc/version", "/a/missing/program"] {
        assert!(!is_on_one_of_these_disks(elsewhere.as_ref(), &disks));
    }
}
