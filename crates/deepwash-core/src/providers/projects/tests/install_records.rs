use std::collections::HashSet;

use super::records::{NPM, PNPM};
use crate::providers::projects::install_records::{read_npm_members, read_pnpm_members};

fn name(members: &[&str]) -> Option<HashSet<String>> {
    Some(members.iter().map(ToString::to_string).collect())
}

fn read_npm(entries: &str) -> Option<HashSet<String>> {
    read_npm_members(&format!(
        r#"{{"lockfileVersion": 3, "packages": {{"packages/app": {{}}, {entries}}}}}"#
    ))
}

#[test]
fn each_record_names_its_members() {
    assert_eq!(read_npm_members(NPM), name(&["packages/app"]));
    assert_eq!(read_pnpm_members(PNPM), name(&["packages/app"]));
}

#[test]
fn line_ends_of_windows_change_nothing() {
    let npm = NPM.replace('\n', "\r\n");
    let pnpm = PNPM.replace('\n', "\r\n");
    assert_eq!(read_npm_members(&npm), name(&["packages/app"]));
    assert_eq!(read_pnpm_members(&pnpm), name(&["packages/app"]));
}

#[test]
fn records_of_another_version_are_refused() {
    for version in ["1", "4", "\"3\""] {
        let record = NPM.replace(": 3", &format!(": {version}"));
        assert_eq!(read_npm_members(&record), None, "{version}");
    }
    for version in ["'6.0'", "'10.0'", "5.4", ""] {
        let record = PNPM.replace("'9.0'", version);
        assert_eq!(read_pnpm_members(&record), None, "{version}");
    }
    assert_eq!(read_pnpm_members(&format!("---\n{PNPM}")), None);
}

#[test]
fn an_npm_entry_that_may_not_be_installed_is_not_a_member() {
    for flag in [
        "extraneous",
        "link",
        "dev",
        "optional",
        "devOptional",
        "peer",
    ] {
        for value in ["true", "null", "0", "\"false\"", "{}"] {
            let entry = format!(r#""packages/old": {{"version": "1.0.0", "{flag}": {value}}}"#);
            assert_eq!(read_npm(&entry), name(&["packages/app"]), "{entry}");
        }
        let entry = format!(r#""packages/old": {{"{flag}": false}}"#);
        assert_eq!(read_npm(&entry), name(&["packages/app", "packages/old"]));
    }
    assert_eq!(read_npm(r#""packages/old": []"#), None);
}

#[test]
fn a_member_that_holds_anything_npm_did_not_install_is_left_out() {
    let hand = "packages/app/node_modules/left/node_modules/hand";
    let extraneous = format!(r#""{hand}": {{"extraneous": true}}"#);
    assert_eq!(read_npm(&extraneous), name(&[]));
    let installed = format!(r#""{hand}": {{"optional": true}}"#);
    assert_eq!(read_npm(&installed), name(&["packages/app"]));
}

#[test]
fn only_the_importers_in_which_pnpm_installed_something_are_members() {
    let record = "lockfileVersion: '9.0'

importers:

  'tools/@odd':
    dependencies:
      left:
        specifier: 1.0.0

  tools/nothing: {}

  \"tools/quoted\":
    dependencies: {}

packages:

  tools/late:
    resolution: {integrity: sha512-a}
";
    assert_eq!(read_pnpm_members(record), name(&["tools/@odd"]));
}
