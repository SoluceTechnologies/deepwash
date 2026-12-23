use std::collections::HashSet;

use super::lock_files::{NPM, PNPM, YARN};
use crate::providers::projects::lock_formats::{
    MemberReader, choose_member_reader, read_npm_members, read_pnpm_members, read_yarn_members,
};

fn name(members: &[&str]) -> Option<HashSet<String>> {
    Some(members.iter().map(ToString::to_string).collect())
}

#[test]
fn each_lock_file_names_its_members() {
    assert_eq!(read_npm_members(NPM), name(&["", "packages/app"]));
    assert_eq!(read_pnpm_members(PNPM), name(&[".", "packages/app"]));
    assert_eq!(read_yarn_members(YARN), name(&[".", "packages/app"]));
}

#[test]
fn line_ends_of_windows_change_nothing() {
    let readers: [(MemberReader, &str); 3] = [
        (read_npm_members, NPM),
        (read_pnpm_members, PNPM),
        (read_yarn_members, YARN),
    ];
    for (read, lock) in readers {
        assert_eq!(read(&lock.replace('\n', "\r\n")), read(lock));
    }
}

#[test]
fn versions_that_name_no_member_or_are_unknown_are_refused() {
    let first_npm = r#"{"lockfileVersion": 1, "packages": {"packages/app": {}}}"#;
    assert_eq!(read_npm_members(first_npm), None);
    assert_eq!(read_npm_members(&NPM.replace(": 3", ": 4")), None);
    assert_eq!(read_pnpm_members(&PNPM.replace("'9.0'", "'10.0'")), None);
    assert_eq!(read_pnpm_members(&PNPM.replace("lockfileV", "v")), None);
    assert_eq!(read_yarn_members("# yarn lockfile v1\n"), None);
    assert!(choose_member_reader("bun.lock").is_none());
}

#[test]
fn an_unfinished_merge_is_refused() {
    for (read, lock) in [
        (read_npm_members as MemberReader, NPM),
        (read_pnpm_members, PNPM),
        (read_yarn_members, YARN),
    ] {
        assert_eq!(read(&format!("{lock}<<<<<<< HEAD\n")), None);
    }
}

#[test]
fn an_installed_package_is_not_a_member_of_an_npm_workspace() {
    let lock =
        r#"{"lockfileVersion": 3, "packages": {"node_modules/left": {}, "a/node_modules/b": {}}}"#;
    assert_eq!(read_npm_members(lock), name(&[]));
}

#[test]
fn an_npm_entry_that_may_not_be_installed_is_not_a_member() {
    let read = |fields: &str| {
        let lock = format!(
            r#"{{"lockfileVersion": 3, "packages": {{"packages/app": {{}}, "packages/old": {fields}}}}}"#
        );
        read_npm_members(&lock)
    };
    for flag in [
        "extraneous",
        "link",
        "dev",
        "optional",
        "devOptional",
        "peer",
    ] {
        for value in ["true", "null", "0", "\"false\"", "{}"] {
            let fields = format!(r#"{{"version": "1.0.0", "{flag}": {value}}}"#);
            assert_eq!(read(&fields), name(&["packages/app"]), "{fields}");
        }
        let fields = format!(r#"{{"{flag}": false}}"#);
        assert_eq!(read(&fields), name(&["packages/app", "packages/old"]));
    }
    assert_eq!(read("[]"), None);
}

#[test]
fn only_the_verified_versions_of_yarn_are_read() {
    for version in ["4", "5", "6", "8", "10"] {
        let lock = YARN.replace("version: 8", &format!("version: {version}"));
        assert_eq!(read_yarn_members(&lock), read_yarn_members(YARN));
    }
    for version in ["", "1", "7", "9", "11", "80", "8 # note"] {
        let lock = YARN.replace("version: 8", &format!("version: {version}"));
        assert_eq!(read_yarn_members(&lock), None, "version {version:?}");
    }
    assert_eq!(read_yarn_members(&YARN.replace("  version: 8\n", "")), None);
    let twice = format!("{YARN}\n__metadata:\n  version: 11\n");
    assert_eq!(read_yarn_members(&twice), None);
}

#[test]
fn only_the_importers_of_pnpm_are_members() {
    let lock = "lockfileVersion: '6.0'

importers:

  'tools/@odd':
    dependencies:
      left:
        specifier: 1.0.0

  tools/plain: {}

  \"tools/quoted\": {}

packages:

  /left@1.0.0:
    resolution: {integrity: sha512-a}

  tools/late: {}
";
    let members = name(&["tools/@odd", "tools/plain"]);
    assert_eq!(read_pnpm_members(lock), members);
    let two_documents = format!(
        "---\nlockfileVersion: '9.0'\nimporters:\n  .:\n    configDependencies: {{}}\n---\n{lock}"
    );
    assert_eq!(
        read_pnpm_members(&two_documents),
        name(&[".", "tools/@odd", "tools/plain"])
    );
}

#[test]
fn only_the_workspace_resolutions_of_yarn_are_members() {
    let lock = r#"__metadata:
  version: 8

"@scope/app@workspace:tools/app":
  resolution: "@scope/app@workspace:tools/app"

"left@npm:1":
  resolution: "left@npm:x@workspace:tools/left"
  dependencies:
    resolution: "other@workspace:tools/other"
"#;
    assert_eq!(read_yarn_members(lock), name(&["tools/app"]));
}
