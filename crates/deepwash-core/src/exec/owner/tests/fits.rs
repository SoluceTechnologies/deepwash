use crate::applications::Source;
use crate::exec::owner::fits::fits_what_was_shown;
use crate::exec::owner::still_installed::{is_among, read_installed};

#[test]
fn only_what_was_shown_or_has_gone_since_is_accepted() {
    let shown = "draw 1.0\ndata 2.0\ntool 3.0";
    let check = |now: &str, installed: &[&str]| {
        fits_what_was_shown(shown, now, &|name| installed.contains(&name))
    };
    assert!(check(shown, &["draw", "data", "tool"]));
    assert!(check("draw 1.0\ntool 3.0", &["draw", "tool"]));
    assert!(check("draw 1.0", &["draw"]));
    for (now, installed) in [
        ("draw 1.0\ntool 3.0", ["draw", "data", "tool"].as_slice()),
        (
            "draw 1.0\ndata 2.0\ntool 3.0\nmore 1.0",
            &["draw", "data", "tool", "more"],
        ),
        ("draw 1.0\ndata 2.1\ntool 3.0", &["draw", "data", "tool"]),
        ("draw 1.0\ndata 2.1\ntool 3.0", &["draw", "tool"]),
        ("draw 1.1", &["draw"]),
        ("data 2.0\ntool 3.0", &["data", "tool"]),
        ("", &[]),
    ] {
        assert!(!check(now, installed), "{now}");
    }
}

#[test]
fn a_package_that_left_its_settings_only_is_gone() {
    let answer =
        "installed\tdraw:amd64\nconfig-files\told\nnot-installed\tnever\nhalf-configured\tbroken\n";
    let installed = read_installed(answer);
    assert_eq!(installed, ["draw:amd64", "broken"]);
    for (name, is_there) in [("draw", true), ("draw:amd64", true), ("old", false)] {
        assert_eq!(is_among(&installed, Source::Apt, name), is_there, "{name}");
    }
}
