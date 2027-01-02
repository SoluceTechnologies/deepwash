use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use deepwash_core::applications::{TraceKind, list_installed_with_times};
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;
use tempfile::TempDir;

const SANDBOX: &str = "DEEPWASH_SANDBOX";
const IS_THE_CHILD: &str = "DEEPWASH_TEST_LISTS_ITS_SANDBOX";
const PLACE: &str = "place: ";
const PROBLEM: &str = "problem: ";
const CAN_TELL: &str = "can tell: ";
const CANCELLED: &str = "cancelled";

#[test]
fn only_what_stands_in_the_sandbox_is_listed() {
    if let Some(how) = env::var_os(IS_THE_CHILD) {
        return print_what_is_listed(how == CANCELLED);
    }
    let folder = TempDir::new().unwrap();
    let sandbox = if cfg!(windows) {
        folder.path().to_path_buf()
    } else {
        fs::canonicalize(folder.path()).unwrap()
    };
    let application = plant_an_application(&sandbox.join("home"));
    let started = plant_a_package_manager(&sandbox);
    let text = list_in_another_process(&sandbox, "1");
    let places: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix(PLACE))
        .collect();
    if cfg!(windows) {
        assert_eq!(places, [""; 0], "{text}");
        assert!(text.contains(PROBLEM) && text.contains(SANDBOX), "{text}");
    } else {
        assert_eq!(places, [application.to_str().unwrap()], "{text}");
    }
    assert_eq!(started.exists(), cfg!(target_os = "linux"), "{text}");
}

#[test]
fn a_cancelled_search_says_so_and_can_tell_nothing() {
    let folder = TempDir::new().unwrap();
    fs::create_dir(folder.path().join("home")).unwrap();
    let text = list_in_another_process(folder.path(), CANCELLED);
    assert_eq!(text.matches("can tell: false").count(), 4, "{text}");
    assert!(cfg!(windows) || text.contains("cancelled"), "{text}");
}

fn print_what_is_listed(is_cancelled: bool) {
    let cancel = CancelToken::new();
    if is_cancelled {
        cancel.cancel();
    }
    let (installed, _) = list_installed_with_times(&Dirs::from_env().unwrap(), &cancel);
    for kind in [
        TraceKind::FlatpakData,
        TraceKind::SnapData,
        TraceKind::BundleIdentifier,
        TraceKind::StoreData,
    ] {
        println!("\n{CAN_TELL}{}", installed.can_tell_what_is_gone(kind));
    }
    for application in installed.applications.iter().chain(&installed.others) {
        let place = application.place.clone().unwrap_or_default();
        println!("\n{PLACE}{}", place.display());
    }
    for problem in installed.unreadable {
        println!("\n{PROBLEM}{}", problem.why);
    }
}

fn plant_an_application(home: &Path) -> PathBuf {
    let folder = home.join("Applications");
    if cfg!(target_os = "macos") {
        let bundle = folder.join("Draw.app");
        let contents = bundle.join("Contents");
        fs::create_dir_all(&contents).unwrap();
        let information = "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key>\
            <string>com.acme.draw</string></dict></plist>";
        fs::write(contents.join("Info.plist"), information).unwrap();
        return bundle;
    }
    fs::create_dir_all(&folder).unwrap();
    let image = folder.join("draw.AppImage");
    fs::write(&image, b"\x7fELF\x02\x01\x01\x00AI\x02").unwrap();
    image
}

fn plant_a_package_manager(sandbox: &Path) -> PathBuf {
    let started = sandbox.join("started");
    let folder = sandbox.join("bin");
    fs::create_dir(&folder).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let program = folder.join("dpkg-query");
        let script = format!("#!/bin/sh\n: > '{}'\n", started.display());
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    started
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test runs itself again, because it may not change its own environment"
)]
fn list_in_another_process(sandbox: &Path, how: &str) -> String {
    let home = sandbox.join("home");
    let usual = env::var_os("PATH").unwrap_or_default();
    let folders = [sandbox.join("bin")]
        .into_iter()
        .chain(env::split_paths(&usual));
    let output = Command::new(env::current_exe().unwrap())
        .args([
            "--nocapture",
            "--exact",
            "only_what_stands_in_the_sandbox_is_listed",
        ])
        .env(SANDBOX, sandbox)
        .env(IS_THE_CHILD, how)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("PATH", env::join_paths(folders).unwrap())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}
