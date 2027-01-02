use super::templates::{
    APPLICATIONS, list_paths, read, refuse, refuse_application, write_application, write_template,
};
use super::{LEFT_OUT, write_rule};

#[test]
fn an_application_cannot_add_a_cache_folder() {
    for (key, value) in [
        ("paths.linux", "['~/.config/editor/CachedData']"),
        ("caches", "['CachedData']"),
        ("below_profile", "['CachedData']"),
        ("user_data.names", "['CachedData']"),
        ("keep", "['Cache']"),
        ("versions", "{}"),
        ("proof", "['Cache']"),
        (
            "moved_by",
            "{ variable = 'A', replaces = { linux = '~/.config/editor' } }",
        ),
        ("elevated", "true"),
        ("min_age_days", "1"),
        ("owner", "'editor-clean'"),
    ] {
        refuse_application(&[(key, value)], "unknown field");
    }
}

#[test]
fn an_application_cannot_change_the_risk_of_its_template() {
    refuse_application(&[("risk", "'costly'")], "unknown field `risk`");
    refuse_application(&[("caution", "'Loaded again'")], "unknown field `caution`");
}

#[test]
fn the_folder_of_an_application_follows_the_rules_of_a_path() {
    for (key, folder, expected) in [
        ("linux", "~/.config", "two at least below '~/'"),
        ("linux", "~/Documents/editor", "may belong to the person"),
        ("linux", "~/.config/*/editor", "folder that programs share"),
        ("linux", "~/.local/share", "folder that programs share"),
        ("linux", "~/.var/app", "folder that programs share"),
        ("linux", "~/.config/editor/", "not a plain name"),
        ("linux", "~/.config/../Documents", "not a plain name"),
        ("linux", "/etc/editor", "starts at no known place"),
        (
            "macos",
            "~/Library/Application Support",
            "folder that programs share",
        ),
        ("macos", "~/Library/Preferences/editor", "Library/Caches"),
        (
            "windows",
            "%LOCALAPPDATA%/Microsoft",
            "folder that programs share",
        ),
        ("windows", "~/AppData/Roaming/editor", "%APPDATA%/"),
    ] {
        for (kind, other) in [("user_data", "cache_root"), ("cache_root", "user_data")] {
            let [key, other] = [kind, other].map(|kind| format!("{kind}.{key}"));
            let folder = format!("['{folder}']");
            refuse_application(&[(&other, "['~/.editor/data']"), (&key, &folder)], expected);
        }
    }
}

#[test]
fn the_folder_of_an_application_ends_with_a_name() {
    for key in ["user_data.linux", "cache_root.linux"] {
        refuse_application(&[(key, "['~/.config/editor/*']")], "ends with '*'");
    }
    let template = write_template(&[("user_data", "['Cache']"), ("cache_root", LEFT_OUT)]);
    let application = write_application(&[
        ("user_data.linux", "['~/snap/editor/*/.config/editor']"),
        ("cache_root.linux", LEFT_OUT),
    ]);
    let rules = read(&template, &application).unwrap();
    let expected = ["~/snap/editor/*/.config/editor/Cache"];
    assert_eq!(list_paths(&rules[0]), expected);
}

#[test]
fn an_application_names_a_folder_for_each_system_that_it_lists() {
    for (key, value) in [
        ("user_data.linux", "[]"),
        ("user_data.macos", "[]"),
        ("user_data", "{}"),
    ] {
        let without_folders = [("user_data.linux", LEFT_OUT), (key, value)];
        refuse_application(&without_folders, "'user_data' names no folder");
    }
    refuse_application(
        &[("cache_root.linux", "[]")],
        "'cache_root' names no folder",
    );
    refuse_application(
        &[("user_data.linux", LEFT_OUT)],
        "missing field `user_data`",
    );
}

#[test]
fn a_cache_root_without_effect_is_refused() {
    let template = write_template(&[("cache_root", LEFT_OUT)]);
    let expected = [
        APPLICATIONS,
        "application 'editor-cache': ",
        "the template 'shell' names no folder below it",
    ];
    refuse(&template, &write_application(&[]), &expected);
}

#[test]
fn a_cache_root_without_the_profiles_of_its_system_is_refused() {
    for system in ["macos", "windows"] {
        let key = format!("cache_root.{system}");
        let expected = format!("'cache_root.{system}' stands without 'user_data.{system}'");
        refuse_application(&[(&key, "['~/.editor/cache']")], &expected);
    }
}

#[test]
fn the_profiles_and_the_cache_root_are_two_folders() {
    let expected = "'user_data' and 'cache_root' both name the folder";
    refuse_application(&[("cache_root.linux", "['~/.config/editor']")], expected);
    let other_letter_case = [
        ("user_data.macos", "['~/.editor/beta', '~/.editor/data']"),
        ("cache_root.macos", "['~/.editor/cache', '~/.editor/Data']"),
    ];
    refuse_application(&other_letter_case, expected);
}

#[test]
fn the_folder_that_holds_the_profiles_is_one_folder() {
    for key in ["user_data.linux", "cache_root.linux"] {
        let folders = "['~/snap/editor/*/.config/editor']";
        refuse_application(
            &[(key, folders)],
            "the template 'shell' takes each folder inside it as a profile",
        );
    }
}

#[test]
fn an_application_names_its_program() {
    refuse_application(
        &[("skip_if_running", LEFT_OUT)],
        "missing field `skip_if_running`",
    );
    refuse_application(&[("skip_if_running", "[]")], "names no program");
    refuse_application(&[("skip_if_running", "['a/b']")], "is not a plain name");
}

#[test]
fn two_folders_of_an_application_never_meet() {
    for changes in [
        [(
            "user_data.linux",
            "['~/.config/editor', '~/.config/editor']",
        )],
        [(
            "user_data.linux",
            "['~/.config/editor', '~/.config/editor/Default']",
        )],
    ] {
        refuse_application(&changes, "can reach the same folder");
    }
}

#[test]
fn an_application_is_checked_as_a_rule() {
    refuse_application(&[("name", "' '")], "'name' is empty");
    refuse_application(&[("source", "'a page'")], "is not a source");
    refuse_application(&[("source", "[]")], "names no source");
    refuse_application(&[("family", "'editors'")], "unknown variant");
    let applications = write_application(&[("id", LEFT_OUT)]);
    let expected = [APPLICATIONS, "application number 1: ", "missing field `id`"];
    refuse(&write_template(&[]), &applications, &expected);
}

#[test]
fn an_application_never_repeats_an_id_or_a_path_of_the_book() {
    let first = write_application(&[]);
    let same_id = write_application(&[
        ("user_data.linux", "['~/.config/other']"),
        ("cache_root.linux", LEFT_OUT),
    ]);
    let same_path = write_application(&[("id", "'other-cache'")]);
    let same_rule = write_rule(&[("paths.linux", "['~/.config/editor/ShaderCache']")]);
    for (other, expected) in [
        (&same_id, "already holds the application 'editor-cache'"),
        (&same_path, "is already in the application 'editor-cache'"),
        (&same_rule, "is already in the rule 'tool-cache'"),
    ] {
        let expected = [APPLICATIONS, expected];
        refuse(&write_template(&[]), &format!("{first}{other}"), &expected);
    }
}

#[test]
fn a_file_of_templates_alone_gives_no_rule() {
    assert!(read(&write_template(&[]), &write_rule(&[])).unwrap().len() == 1);
}
