use std::path::{Path, PathBuf};

use super::fixtures::{choose_home, locate_usual_dirs, plan_protection};
use crate::safety::protected::ProtectedPaths;
use crate::safety::system::System;

const OTHER_PEOPLE: [(System, &str, &str); 3] = [
    (
        System::Linux,
        "/home/other",
        ".config/google-chrome/Default/Cache",
    ),
    (
        System::MacOs,
        "/Users/other",
        "Library/Application Support/Google/Chrome/Default/Cache",
    ),
    (
        System::Windows,
        r"C:\Users\other",
        "AppData/Local/Google/Chrome/User Data/Default/Cache",
    ),
];

#[test]
fn the_cache_of_another_person_is_refused() {
    for (system, other_home, cache) in OTHER_PEOPLE {
        let own_home = choose_home(system);
        let is_refused = |protection: &ProtectedPaths, home: &str| {
            let path = PathBuf::from(format!("{home}/{cache}"));
            protection.check_path(&path).is_err()
        };
        let protection = plan_protection(system, own_home);
        assert!(!is_refused(&protection, own_home), "{system:?}");
        assert!(is_refused(&protection, other_home), "{system:?}");

        let other_dirs = locate_usual_dirs(system, other_home);
        let account_home = Some(Path::new(own_home));
        let protection = ProtectedPaths::plan(system, &other_dirs, account_home, &|_| None);
        assert!(!is_refused(&protection, own_home), "{system:?}");
        assert!(is_refused(&protection, other_home), "HOME {system:?}");

        let protection = ProtectedPaths::plan(system, &other_dirs, None, &|_| None);
        assert!(!is_refused(&protection, other_home), "{system:?}");
        assert!(is_refused(&protection, own_home), "{system:?}");
    }
}

#[test]
fn a_variable_cannot_open_the_profile_of_another_person() {
    let dirs = locate_usual_dirs(System::Linux, "/home/me");
    for (variable, value) in [
        ("CHROME_USER_DATA_DIR", "/home/other/.config/google-chrome"),
        ("CHROME_CONFIG_HOME", "/home/other/.config"),
        ("XDG_CONFIG_HOME", "/home/other/.config"),
    ] {
        let protection = ProtectedPaths::plan(System::Linux, &dirs, Some(&dirs.home), &|name| {
            (name == variable).then(|| value.into())
        });
        let cache = Path::new("/home/other/.config/google-chrome/Default/Cache");
        assert!(protection.check_path(cache).is_err(), "{variable}");
    }
}

#[test]
fn a_variable_cannot_open_a_folder_inside_another_protected_one() {
    let dirs = locate_usual_dirs(System::Linux, "/home/me");
    for (user_data, cache) in [
        ("/home/me/.mozilla/firefox", "Default/Cache"),
        ("/home/me/.config/chromium/Default", "ShaderCache"),
        ("/home/me/.ssh", "ShaderCache"),
        ("/usr/share/chrome", "Default/Cache"),
    ] {
        let protection = ProtectedPaths::plan(System::Linux, &dirs, Some(&dirs.home), &|name| {
            (name == "CHROME_USER_DATA_DIR").then(|| user_data.into())
        });
        let path = format!("{user_data}/{cache}");
        assert!(protection.check_path(Path::new(&path)).is_err(), "{path}");
    }
}

#[test]
fn a_profile_on_a_windows_drive_seen_from_linux_stays_closed() {
    let cache = "AppData/Local/Google/Chrome/User Data/Default/Cache";
    for home in ["/home/me", "/mnt/c/Users/me"] {
        let protection = plan_protection(System::Linux, home);
        let path = format!("/mnt/c/Users/me/{cache}");
        assert!(protection.check_path(Path::new(&path)).is_err(), "{home}");
    }
}

#[test]
fn an_account_whose_home_holds_the_homes_of_people_opens_none_of_them() {
    for (system, other_home, cache) in OTHER_PEOPLE {
        let (folder_of_homes, top, separator) = match system {
            System::Linux => ("/home", "/", "/"),
            System::MacOs => ("/Users", "/", "/"),
            System::Windows => (r"C:\Users", r"C:\", r"\"),
        };
        let path = PathBuf::from(format!("{other_home}/{cache}"));
        for own_home in [
            folder_of_homes,
            top,
            &format!("{folder_of_homes}{separator}"),
        ] {
            let dirs = locate_usual_dirs(system, own_home);
            for account_home in [Some(Path::new(own_home)), None] {
                for variable in ["CHROME_USER_DATA_DIR", "XDG_CONFIG_HOME", "LOCALAPPDATA"] {
                    let value = match variable {
                        "CHROME_USER_DATA_DIR" => "/home/other/.config/google-chrome".to_string(),
                        "XDG_CONFIG_HOME" => "/home/other/.config".to_string(),
                        _ => format!(r"{other_home}\AppData\Local"),
                    };
                    let protection = ProtectedPaths::plan(system, &dirs, account_home, &|name| {
                        (name == variable).then(|| value.clone().into())
                    });
                    let outcome = protection.check_path(&path);
                    assert!(outcome.is_err(), "{own_home} {variable}");
                }
            }
        }
    }
}
