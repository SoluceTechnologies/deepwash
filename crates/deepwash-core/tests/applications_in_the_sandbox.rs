use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use deepwash_core::applications::list_installed;
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;
use tempfile::TempDir;

const SANDBOX: &str = "DEEPWASH_SANDBOX";
const IS_THE_CHILD: &str = "DEEPWASH_TEST_LISTS_ITS_SANDBOX";
const PLACE: &str = "place: ";
const PROBLEM: &str = "problem: ";

#[test]
fn only_what_stands_in_the_sandbox_is_listed() {
    if env::var_os(IS_THE_CHILD).is_some() {
        return print_what_is_listed();
    }
    let folder = TempDir::new().unwrap();
    let sandbox = if cfg!(windows) {
        folder.path().to_path_buf()
    } else {
        fs::canonicalize(folder.path()).unwrap()
    };
    let application = plant_an_application(&sandbox.join("home"));
    let started = plant_a_package_manager(&sandbox);
    let text = list_in_another_process(&sandbox);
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

fn print_what_is_listed() {
    let installed = list_installed(&Dirs::from_env().unwrap(), &CancelToken::new());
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
fn list_in_another_process(sandbox: &Path) -> String {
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
        .env(IS_THE_CHILD, "1")
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("PATH", env::join_paths(folders).unwrap())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}
