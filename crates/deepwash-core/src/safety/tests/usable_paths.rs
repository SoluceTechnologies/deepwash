use std::path::Path;

use super::fixtures::{choose_home, locate_usual_dirs, plan_protection};
use crate::safety::protected::ProtectedPaths;
use crate::safety::spelling::check_spelling;
use crate::safety::system::System;

fn is_usable(system: System, home: &str, path: &str) -> bool {
    let path = Path::new(path);
    check_spelling(system, path).is_ok() && plan_protection(system, home).check_path(path).is_ok()
}

fn assert_usable(system: System, home: &str, paths: &[&str]) {
    for path in paths {
        assert!(is_usable(system, home, path), "{system:?} {path}");
    }
}

fn assert_refused(system: System, home: &str, paths: &[&str]) {
    for path in paths {
        assert!(!is_usable(system, home, path), "{system:?} {path}");
    }
}

#[test]
fn ordinary_folders_are_usable() {
    assert_usable(
        System::Linux,
        choose_home(System::Linux),
        &[
            "/home/me/projects/app/node_modules",
            "/home/me/projects/app/target/",
            "/home/me/.cache/pip",
            "/home/me/.cache/google-chrome/Default/Cache",
            "/home/me/.cache/deepwash/sizes",
            "/home/me/.config/editor/Cache",
            "/home/me/.docker/buildx",
            "/home/me/projects/sshd.config",
            "/home/me/projects/back\\slash",
            "/home/me/projects/nul.",
            "/mnt/disk/projects/app/target",
            "/media/me/disk/app/target",
            "/run/media/me/disk/app/target",
            "/opt/build/target",
            "/srv/app/node_modules",
            "/tmp/build",
            "/library/build",
        ],
    );
    assert_usable(
        System::MacOs,
        choose_home(System::MacOs),
        &[
            "/Users/me/projects/app/node_modules",
            "/Users/me/Library/Caches/pip",
            "/Users/me/Library/Caches/Google/Chrome",
            "/Users/me/Library/Developer/Xcode/DerivedData",
            "/System/Volumes/Data/Users/me/projects/app/target",
            "/Volumes/Disk/app/target",
            "/opt/build/target",
            "/private/tmp/build",
        ],
    );
    assert_usable(
        System::Windows,
        choose_home(System::Windows),
        &[
            r"C:\Users\me\projects\app\node_modules",
            r"\\?\C:\Users\me\projects\app\target",
            r"C:/Users/me/projects/app/target",
            r"C:\Users\me\AppData\Local\Temp\build",
            r"C:\Users\me\AppData\Local\npm-cache",
            r"C:\Users\me\projects\console",
            r"C:\Users\me\projects\.next",
            r"C:\Users\me\projects\com10",
            r"D:\work\app\target",
            r"C:\work\target",
        ],
    );
}

#[test]
fn home_under_var_is_usable() {
    let home = "/var/home/u";
    assert_usable(System::Linux, home, &["/var/home/u/p/node_modules"]);
    assert_refused(
        System::Linux,
        home,
        &[
            "/var/lib/x",
            "/var/home",
            "/var/home/u",
            "/var/home/u/p",
            "/var/home/other/p/node_modules",
            "/var/home/user/p/node_modules",
            "/var/home/u/.ssh/id",
            "/var/home/u/.mozilla/firefox",
        ],
    );
    let temporary_home = "/private/var/folders/ab/T/home";
    assert_usable(
        System::MacOs,
        temporary_home,
        &["/private/var/folders/ab/T/home/p/node_modules"],
    );
    assert_refused(System::MacOs, temporary_home, &["/private/var/folders/ab"]);
}

#[test]
fn root_home_is_usable_for_root() {
    assert_usable(System::Linux, "/root", &["/root/p/node_modules"]);
    assert_refused(
        System::Linux,
        "/root",
        &["/root", "/root/p", "/root/.ssh/x", "/etc/x", "/usr/lib/x"],
    );
}

#[test]
fn a_home_that_is_a_system_folder_opens_nothing() {
    for home in ["/", "/usr", "/var", "/etc"] {
        assert_refused(
            System::Linux,
            home,
            &["/usr/lib/x", "/var/lib/x", "/etc/ssl/x", "/root/a/b"],
        );
    }
    assert_refused(System::Windows, r"C:\", &[r"C:\Windows\System32\x"]);
}

#[test]
fn a_network_share_is_usable_only_when_it_holds_the_home() {
    let home = r"\\server\homes\me";
    assert_usable(
        System::Windows,
        home,
        &[
            r"\\server\homes\me\app\target",
            r"\\?\UNC\SERVER\homes\me\app\target",
        ],
    );
    assert_refused(
        System::Windows,
        home,
        &[
            r"\\server\homes",
            r"\\server\other\app\target",
            r"\\server\homes\me\.ssh\x",
        ],
    );
}

#[test]
fn variables_only_add_protection() {
    let moved = [
        ("SystemRoot", r"E:\Win"),
        ("ProgramFiles", r"F:\Apps"),
        ("ProgramData", r"G:\Shared"),
        ("LOCALAPPDATA", r"H:\Local"),
    ];
    let dirs = locate_usual_dirs(System::Windows, r"D:\Users\me");
    let plan = |variables: &[(&str, &str)]| {
        ProtectedPaths::plan(System::Windows, &dirs, Some(&dirs.home), &|wanted| {
            let found = variables.iter().find(|(name, _)| *name == wanted);
            found.map(|(_, value)| value.into())
        })
    };
    let usual = [
        r"C:\Windows\x",
        r"C:\Program Files\x",
        r"C:\ProgramData",
        r"D:\Windows\x",
        r"D:\Program Files\x",
        r"D:\Users\me\AppData\Local\Google\Chrome\User Data",
    ];
    let added = [
        r"E:\Win\System32",
        r"F:\Apps\x",
        r"G:\Shared",
        r"G:\Shared\Microsoft\Windows Defender\x",
        r"H:\Local\Google\Chrome\User Data\Default",
    ];
    let protection = plan(&moved);
    for path in usual.iter().chain(&added) {
        assert!(protection.check_path(Path::new(path)).is_err(), "{path}");
    }
    for odd in ["", "Windows", r"..\Windows", "C:", "%SystemRoot%"] {
        let protection = plan(&moved.map(|(name, _)| (name, odd)));
        for path in usual {
            assert!(
                protection.check_path(Path::new(path)).is_err(),
                "{odd} {path}"
            );
        }
        let project = Path::new(r"D:\Users\me\projects\app\target");
        assert!(protection.check_path(project).is_ok(), "{odd}");
    }
}

#[test]
fn moved_settings_folders_are_protected() {
    let dirs = locate_usual_dirs(System::Linux, "/home/me");
    let protection =
        ProtectedPaths::plan(System::Linux, &dirs, Some(&dirs.home), &|name| match name {
            "XDG_CONFIG_HOME" => Some("/data/settings".into()),
            "GNUPGHOME" => Some("/data/keys".into()),
            _ => None,
        });
    for path in [
        "/data/settings/google-chrome/Default",
        "/data/settings",
        "/data/keys/private-keys-v1.d",
        "/home/me/.config/google-chrome/Default",
    ] {
        assert!(protection.check_path(Path::new(path)).is_err(), "{path}");
    }
    assert!(protection.check_path(Path::new("/data/app/target")).is_ok());
}
