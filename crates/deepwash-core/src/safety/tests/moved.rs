use std::env;
use std::path::Path;

use super::fixtures::{choose_home, locate_usual_dirs};
use crate::safety::protected::ProtectedPaths;
use crate::safety::system::System;

fn plan(system: System, name: &str, value: &str) -> ProtectedPaths {
    let dirs = locate_usual_dirs(system, choose_home(system));
    ProtectedPaths::plan(system, &dirs, Some(&dirs.home), &|wanted| {
        (wanted == name).then(|| value.into())
    })
}

fn is_refused(protection: &ProtectedPaths, path: &str) -> bool {
    protection.check_path(Path::new(path)).is_err()
}

#[test]
fn files_named_by_a_variable_are_protected() {
    for name in [
        "KUBECONFIG",
        "AWS_SHARED_CREDENTIALS_FILE",
        "AWS_CONFIG_FILE",
    ] {
        for system in [System::Linux, System::MacOs] {
            let protection = plan(system, name, "/data/work/secret");
            for path in ["/data/work/secret", "/data/work", "/data/work/secret/x"] {
                assert!(is_refused(&protection, path), "{name} {path}");
            }
            assert!(!is_refused(&protection, "/data/work/app"), "{name}");
        }
        let protection = plan(System::Windows, name, r"D:\work\secret");
        assert!(is_refused(&protection, r"d:\WORK\secret"));
        assert!(!is_refused(&protection, r"D:\work\app"));
    }
}

#[test]
fn a_variable_that_lists_several_files_protects_each_of_them() {
    let root = if cfg!(windows) { "D:/" } else { "/" };
    let locate = |path: &str| format!("{root}{path}");
    let files = [
        locate("first/config"),
        "relative".into(),
        String::new(),
        locate("second/config"),
    ];
    let value = env::join_paths(&files).unwrap();
    let protection = plan(System::CURRENT, "KUBECONFIG", value.to_str().unwrap());
    for path in ["first/config", "second/config", "second"] {
        assert!(is_refused(&protection, &locate(path)), "{path}");
    }
    assert!(!is_refused(&protection, &locate("third/app")));
}

#[test]
fn a_file_name_that_holds_the_separator_is_protected_whole() {
    let protection = plan(System::Linux, "AWS_CONFIG_FILE", "/data/a:b/config");
    assert!(is_refused(&protection, "/data/a:b/config"));
}

#[test]
fn a_variable_that_starts_with_a_tilde_means_the_home() {
    let protection = plan(
        System::Linux,
        "AWS_CONFIG_FILE",
        "~/projects/work/secret/config",
    );
    assert!(is_refused(
        &protection,
        "/home/me/projects/work/secret/config"
    ));
    assert!(is_refused(&protection, "/home/me/projects/work/secret"));
}

#[test]
fn machines_moved_by_a_variable_are_protected() {
    for name in ["COLIMA_HOME", "LIMA_HOME"] {
        let protection = plan(System::MacOs, name, "/data/machines");
        assert!(is_refused(&protection, "/data/machines/default/disk"));
    }
}
