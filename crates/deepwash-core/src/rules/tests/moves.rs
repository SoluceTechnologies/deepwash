use super::{LEFT_OUT, accept, refuse};
use crate::rules::Start;
use crate::safety::System;

const MOVED: &str = "{ variable = 'TOOL_CACHE', replaces = { linux = '~/.cache/tool' } }";

#[test]
fn a_moved_place_knows_its_variable_and_what_it_replaces() {
    let rule = accept(&[
        ("paths.linux", "['~/.cache/tool/data', '~/.tool/data']"),
        ("paths.macos", "['~/.cache/tool/data']"),
        ("moved_by", MOVED),
    ]);
    let moved = rule.places[0].moved_by.as_ref().unwrap();
    assert_eq!(moved.variable, "TOOL_CACHE");
    assert_eq!(moved.replaces.start(), Start::Home);
    assert_eq!(moved.replaces.components().len(), 2);
    assert!(rule.places[1].moved_by.is_none());
    assert!(rule.places[2].moved_by.is_none());
}

#[test]
fn a_variable_never_leads_the_whole_path_or_what_matches_right_below_it() {
    for path in [
        "~/.cache/tool",
        "~/.cache/tool/*",
        "~/.cache/tool/*/*",
        "~/.cache/tool/*/cache",
        "~/.cache/tool/*/*/build",
    ] {
        let paths = format!("['{path}']");
        let changes = [("paths.linux", paths.as_str()), ("moved_by", MOVED)];
        refuse(&changes, "where files of a person may stand");
        let [path, moved] = changes;
        refuse(&[path, moved, ("proof", "['.tool']")], "a person may stand");
    }
    let named = ("paths.linux", "['~/.cache/tool/data/*']");
    accept(&[named, ("moved_by", MOVED)]);
    let rule = accept(&[named, ("moved_by", MOVED), ("proof", "['.tool']")]);
    assert_eq!(rule.places[0].proof, [".tool"]);
}

#[test]
fn a_proof_without_a_variable_is_refused() {
    refuse(&[("proof", "['.tool']")], "'proof' has no effect");
}

#[test]
fn what_a_variable_replaces_is_the_beginning_of_a_path() {
    for replaced in ["~/.cache/too", "~/.cache/tool/data", "~/.cache/other"] {
        let moved = format!("{{ variable = 'A', replaces = {{ linux = '{replaced}' }} }}");
        refuse(&[("moved_by", &moved)], "begins no path");
    }
    let moved = "{ variable = 'A', replaces = { macos = '~/.cache/tool' } }";
    refuse(&[("moved_by", moved)], "begins no path");
    let moved = "{ variable = 'A', replaces = {} }";
    refuse(
        &[("moved_by", moved)],
        "'moved_by.replaces' names no system",
    );
}

#[test]
fn what_a_variable_replaces_is_one_folder() {
    let star = ("paths.linux", "['~/.cache/tool/*/data']");
    let moved = "{ variable = 'A', replaces = { linux = '~/.cache/tool/*' } }";
    refuse(&[star, ("moved_by", moved)], "must name one place");
    let moved = "{ variable = 'A', replaces = { linux = '/var/tool' } }";
    refuse(&[("moved_by", moved)], "starts at no known place");
}

#[test]
fn a_variable_is_written_by_its_bare_name() {
    for variable in ["", "$TOOL", "%TOOL%", "TOOL CACHE", "1TOOL", "TOOL-CACHE"] {
        let moved = MOVED.replace("TOOL_CACHE", variable);
        refuse(&[("moved_by", &moved)], "is not the name of a variable");
    }
}

#[test]
fn no_variable_moves_an_elevated_place() {
    let moved = "{ variable = 'A', replaces = { macos = '/Library/Caches/tool' } }";
    let changes = [
        ("elevated", "true"),
        ("paths.linux", LEFT_OUT),
        ("paths.macos", "['/Library/Caches/tool/data']"),
        ("moved_by", moved),
    ];
    refuse(&changes, "elevated rule cannot be moved");
}

#[test]
fn versions_name_the_link_to_the_current_one() {
    let star = ("paths.linux", "['~/.local/share/tool/versions/*']");
    let none = accept(&[star, ("versions", "{}")]);
    assert!(none.versions.unwrap().current.is_empty());
    let link = "{ current = { linux = '~/.local/bin/tool' } }";
    let rule = accept(&[star, ("versions", link)]);
    let current = rule.versions.unwrap().current;
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].0, System::Linux);
    assert_eq!(current[0].1.components().len(), 3);
}

#[test]
fn a_wrong_link_to_the_current_version_is_refused() {
    let star = ("paths.linux", "['~/.cache/tool/*']");
    for (current, expected) in [
        ("{}", "'versions.current' names no system"),
        ("{ linux = '~/.local/bin/*' }", "must name one place"),
        ("{ linux = '~/../bin/tool' }", "is not a plain name"),
        ("{ linux = '/usr/bin/tool' }", "starts at no known place"),
        ("{ macos = '~/.local/bin/tool' }", "no path for that system"),
        ("{ linux = '~/bin/tool' }", "may belong to the person"),
        ("{ linux = '~/Projects/tool' }", "may belong to the person"),
        ("{ macos = '~/Library/Fonts/tool' }", "'Library/Caches'"),
    ] {
        let versions = format!("{{ current = {current} }}");
        refuse(&[star, ("versions", &versions)], expected);
    }
}
