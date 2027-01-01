use super::{LEFT_OUT, accept, refuse};
use crate::rules::{Component, PathPattern, Start};

const SYSTEMS: [&str; 3] = ["linux", "macos", "windows"];

fn refuse_path(system: &str, path: &str, expected: &str) {
    let key = format!("paths.{system}");
    let paths = format!("['~/good/place', '{path}']");
    refuse(&[("paths.linux", LEFT_OUT), (&key, &paths)], expected);
}

fn accept_path(system: &str, path: &str) -> PathPattern {
    let key = format!("paths.{system}");
    let paths = format!("['{path}']");
    let rule = accept(&[("paths.linux", LEFT_OUT), (&key, &paths)]);
    rule.places[0].pattern.clone()
}

fn refuse_elevated_path(system: &str, path: &str, expected: &str) {
    let (key, paths) = (format!("paths.{system}"), format!("['{path}']"));
    let changes = [
        ("elevated", "true"),
        ("paths.linux", LEFT_OUT),
        (&key, &paths),
    ];
    refuse(&changes, expected);
}

fn accept_elevated_path(system: &str, path: &str) -> PathPattern {
    let (key, paths) = (format!("paths.{system}"), format!("['{path}']"));
    let changes = [
        ("elevated", "true"),
        ("paths.linux", LEFT_OUT),
        (&key, &paths),
    ];
    let rule = accept(&changes);
    assert!(rule.is_elevated);
    rule.places[0].pattern.clone()
}

#[test]
fn a_path_starts_at_a_known_place() {
    for system in SYSTEMS {
        for path in [
            "",
            "~",
            "~other/a/b",
            ".cache/tool",
            "/var/cache/tool",
            "$HOME/.cache/tool",
            "%TEMP%/tool",
            "%localappdata%/tool",
            "%SystemRoot%/Temp",
            "C:/Users/a/b",
            "file:///a/b",
        ] {
            refuse_path(system, path, "starts at no known place");
        }
    }
    for system in ["linux", "macos"] {
        refuse_path(system, "%LOCALAPPDATA%/tool", "starts at no known place");
        refuse_path(system, "%APPDATA%/tool", "starts at no known place");
    }
    for (path, start) in [
        ("~/.tool/cache", Start::Home),
        ("%LOCALAPPDATA%/tool", Start::LocalAppData),
        ("%APPDATA%/tool", Start::RoamingAppData),
    ] {
        assert_eq!(accept_path("windows", path).start(), start);
    }
}

#[test]
fn only_an_elevated_rule_starts_outside_the_home() {
    for system in SYSTEMS {
        refuse_elevated_path(system, "~/.cache/tool", "starts at no known place");
        refuse_elevated_path(system, "%LOCALAPPDATA%/tool", "starts at no known place");
        refuse_elevated_path(system, "%APPDATA%/tool", "starts at no known place");
    }
    refuse_elevated_path("linux", "%SystemRoot%/Temp", "starts at no known place");
    refuse_elevated_path("windows", "/Windows/Temp", "starts at no known place");
    refuse_elevated_path("windows", "C:/Windows/Temp", "starts at no known place");
    let caches = accept_elevated_path("macos", "/Library/Caches/*");
    assert_eq!(caches.start(), Start::FilesystemRoot);
    let temporary = accept_elevated_path("windows", "%SystemRoot%/Temp");
    assert_eq!(temporary.start(), Start::SystemRoot);
}

#[test]
fn an_elevated_path_names_two_folders_below_the_root() {
    for path in ["/var", "/var/*", "/var/*/cache"] {
        refuse_elevated_path("linux", path, "names too few folders");
    }
    for path in ["/", "//var/cache", "/var/../etc"] {
        refuse_elevated_path("linux", path, "is not a plain name");
    }
    refuse_elevated_path("linux", "/*/cache", "before the first name");
    refuse_elevated_path("windows", "%SystemRoot%/*", "before the first name");
}

#[test]
fn a_component_that_is_no_plain_name_is_refused() {
    for path in [
        "~/.cache/../Documents",
        "~/.cache/..",
        "~/.cache/.. /Documents",
        "~/.cache/./tool",
        "~/.cache/tool.",
        "~/.cache//tool",
        "~/.cache/tool/",
        "~//.cache/tool",
        r"~/.cache\tool/a",
        r"~/.cache/..\Documents",
        "~/.cache/**",
        "~/.cache/**/tool",
        "~/.cache/tool*",
        "~/.cache/*.log/tool",
        "~/.cache/C:/Users",
        "~/.cache/%NAME%/tool",
    ] {
        for system in SYSTEMS {
            refuse_path(system, path, "is not a plain name");
        }
    }
}

#[test]
fn a_wildcard_never_comes_before_the_first_name() {
    for path in ["~/*", "~/*/cache", "~/*/*/cache"] {
        for system in SYSTEMS {
            refuse_path(system, path, "before the first name");
        }
    }
    for path in ["%LOCALAPPDATA%/*", "%APPDATA%/*/Cache"] {
        refuse_path("windows", path, "before the first name");
    }
}

#[test]
fn a_path_has_two_components_below_home_at_least() {
    for path in ["~/.cache", "~/.npm", "~/Library", "~/AppData"] {
        for system in SYSTEMS {
            refuse_path(system, path, "names too few folders");
        }
    }
    accept_path("linux", "~/.npm/_cacache");
}

#[test]
fn a_shared_folder_is_never_taken_whole() {
    for folder in [
        ".local/share",
        ".local/state",
        "Library/Caches",
        "Library/Application Support",
        "Library/Logs",
        "Library/Containers",
        "Library/Group Containers",
        "AppData/Local",
        "AppData/LocalLow",
        "AppData/Roaming",
        ".var/app",
        "library/caches",
    ] {
        for system in SYSTEMS {
            refuse_path(system, &format!("~/{folder}"), "folder that programs share");
            let everything_inside = format!("~/{folder}/*");
            refuse_path(system, &everything_inside, "folder that programs share");
        }
    }
    for path in [
        "~/.cache/*",
        "~/.config/*",
        "~/snap/*",
        "~/.local/*",
        "~/.var/*",
        "~/Library/*",
        "~/Library/*/*",
        "~/AppData/*",
        "~/.cache/*/*",
        "~/.var/app/*/*",
    ] {
        refuse_path("linux", path, "folder that programs share");
    }
}

#[test]
fn a_folder_of_one_program_below_a_shared_one_is_accepted() {
    for path in [
        "~/.cache/tool",
        "~/.cache/tool/*",
        "~/.local/share/tool",
        "~/.var/app/*/cache",
        "~/Library/Containers/*/Data/Library/Caches",
        "~/snap/tool/common/.cache",
        "~/.tool/*",
    ] {
        accept_path("macos", path);
    }
    accept_path("windows", "~/AppData/LocalLow/tool");
}

#[test]
fn a_folder_of_windows_that_a_variable_names_is_written_with_it() {
    for (path, expected) in [
        ("~/AppData/Local/tool", "%LOCALAPPDATA%/"),
        ("~/appdata/local/*/cache", "%LOCALAPPDATA%/"),
        ("~/AppData/Roaming/tool", "%APPDATA%/"),
    ] {
        refuse_path("windows", path, expected);
    }
}

#[test]
fn a_pattern_gives_its_components_and_what_stands_before_the_first_wildcard() {
    let name = |text: &str| Component::Name(text.to_string());
    let inner = accept_path("linux", "~/.tool/data/*/cache");
    let expected = [
        name(".tool"),
        name("data"),
        Component::Wildcard,
        name("cache"),
    ];
    assert_eq!(inner.components(), expected);
    assert_eq!(inner.list_fixed_components(), &expected[..2]);
    assert!(!inner.ends_with_wildcard());
    let plain = accept_path("linux", "~/.tool/data");
    assert_eq!(plain.list_fixed_components(), plain.components());
    assert!(accept_path("linux", "~/.tool/*").ends_with_wildcard());
}
