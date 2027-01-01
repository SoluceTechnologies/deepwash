use super::{LEFT_OUT, SYSTEMS, accept, accept_path, refuse, refuse_path};
use crate::rules::{Component, PathPattern, Start};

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
fn an_elevated_path_is_strictly_inside_one_of_five_places() {
    for path in [
        "/Library/Caches/*",
        "/Library/Caches/tool",
        "/Library/Logs/tool/*",
        "/private/var/log/tool",
    ] {
        let pattern = accept_elevated_path("macos", path);
        assert_eq!(pattern.start(), Start::FilesystemRoot);
        refuse_elevated_path("linux", path, "no elevated rule on Linux");
        refuse_elevated_path("windows", path, "strictly inside '%SystemRoot%/Temp'");
    }
    for path in [
        "%SystemRoot%/Temp/*",
        "%SystemRoot%/SoftwareDistribution/Download/*",
    ] {
        let pattern = accept_elevated_path("windows", path);
        assert_eq!(pattern.start(), Start::SystemRoot);
        refuse_elevated_path("macos", path, "strictly inside '/Library/Caches'");
    }
    for path in [
        "/",
        "/*",
        "/Library",
        "/Library/*",
        "/Library/*/tool",
        "/Library/Caches",
        "/Library/CachesOfSomebody/tool",
        "/library/caches/tool",
        "//Library/Caches/tool",
        "/private/var/*",
        "/var/log/tool",
        "/System/Library",
        "/Users/alice/Library/Caches/*",
        "~/.cache/tool",
        "~/Library/Caches/tool",
    ] {
        refuse_elevated_path("macos", path, "strictly inside '/Library/Caches'");
    }
    for path in [
        "%SystemRoot%/*",
        "%SystemRoot%/Temp",
        "%SystemRoot%/System32/*",
        "%SystemRoot%/SoftwareDistribution/*",
        "%LOCALAPPDATA%/tool",
        "%APPDATA%/tool",
        "~/.tool/cache",
        "C:/Windows/Temp/*",
    ] {
        refuse_elevated_path("windows", path, "strictly inside '%SystemRoot%/Temp'");
    }
    for path in [
        "/home/alice/.cache/*",
        "/etc/ssh",
        "/var/cache/tool",
        "~/.cache/tool",
    ] {
        refuse_elevated_path("linux", path, "no elevated rule on Linux");
    }
    for path in [
        "/Library/Caches/",
        "/Library/Caches/../Keychains",
        "/Library/Caches//tool",
    ] {
        refuse_elevated_path("macos", path, "is not a plain name");
    }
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
        "~/.cache/tool?",
        "~/.cache/<tool>",
        "~/.cache/a|b",
        "~/.cache/\"tool\"",
        "~/.cache/tool\u{200b}",
        "~/.cache/\u{17f}hared",
        "~/.cache/a\u{a0}tool",
    ] {
        for system in SYSTEMS {
            refuse_path(system, path, "is not a plain name");
        }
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
