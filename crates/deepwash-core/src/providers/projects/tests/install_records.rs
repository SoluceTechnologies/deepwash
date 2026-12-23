use std::collections::HashMap;

use super::records::{NPM, NPM_LINKED, PNPM, PNPM_FETCHED};
use crate::providers::projects::install_records::{Form, NamedPackages};
use crate::providers::projects::npm_record::read_npm_packages;
use crate::providers::projects::pnpm_record::{add_hoisted_packages, read_pnpm_packages};

fn name(folders: &[(&str, &[(&str, Form)])]) -> NamedPackages {
    let named = folders.iter().map(|(folder, packages)| {
        let packages = packages.iter();
        let packages: HashMap<_, _> = packages
            .map(|(name, form)| (name.to_string(), *form))
            .collect();
        (folder.to_string(), packages)
    });
    named.collect()
}

fn read_npm(entries: &str) -> Option<NamedPackages> {
    read_npm_packages(&format!(
        r#"{{"lockfileVersion": 3, "packages": {{"packages/app": {{}}, {entries}}}}}"#
    ))
}

#[test]
fn each_record_names_the_packages_of_each_folder() {
    let left: &[(&str, Form)] = &[("left", Form::Any)];
    let top = [("app", Form::Link), ("left", Form::Any)];
    let npm = name(&[("", &top), ("packages/app", left)]);
    let pnpm = name(&[("packages/app", left)]);
    for line_end in ["\n", "\r\n"] {
        let read_again = |record: &str| record.replace('\n', line_end);
        assert_eq!(read_npm_packages(&read_again(NPM)), Some(npm.clone()));
        assert_eq!(read_pnpm_packages(&read_again(PNPM)), Some(pnpm.clone()));
    }
    let fetched = name(&[("packages/app", left), ("packages/other", left)]);
    assert_eq!(read_pnpm_packages(PNPM_FETCHED), Some(fetched));
    let linked = read_npm_packages(NPM_LINKED).unwrap();
    assert_eq!(linked["packages/other"]["left"], Form::Link);
}

#[test]
fn records_of_another_version_are_refused() {
    for version in ["1", "4", "\"3\""] {
        let record = NPM.replace(": 3", &format!(": {version}"));
        assert_eq!(read_npm_packages(&record), None, "{version}");
    }
    for version in ["'6.0'", "'10.0'", "5.4", ""] {
        let record = PNPM.replace("'9.0'", version);
        assert_eq!(read_pnpm_packages(&record), None, "{version}");
    }
    assert_eq!(read_pnpm_packages(&format!("---\n{PNPM}")), None);
}

#[test]
fn a_package_in_which_npm_saw_something_extraneous_is_not_named() {
    let entries = |hand: &str, flags: &str| {
        format!(r#""packages/app/node_modules/left": {{}}, "{hand}": {{{flags}}}"#)
    };
    let left_only = name(&[("packages/app", &[("left", Form::Any)])]);
    let nothing = name(&[("packages/app", &[])]);
    let beside = "packages/app/node_modules/@scope/hand";
    let below = "packages/app/node_modules/left/node_modules/hand";
    let extraneous = r#""extraneous": true"#;
    let bundled = r#""extraneous": true, "inBundle": true"#;
    assert_eq!(
        read_npm(&entries(beside, extraneous)),
        Some(left_only.clone())
    );
    assert_eq!(read_npm(&entries(beside, bundled)), Some(left_only.clone()));
    assert_eq!(read_npm(&entries(below, extraneous)), Some(nothing));
    assert_eq!(read_npm(&entries(below, bundled)), Some(left_only.clone()));
    assert_eq!(read_npm(&entries(below, r#""dev": true"#)), Some(left_only));
}

#[test]
fn what_is_inside_a_package_does_not_name_the_package() {
    let deep = r#""packages/app/node_modules/left/node_modules/deep": {}"#;
    assert_eq!(read_npm(deep), Some(name(&[("packages/app", &[])])));
}

#[test]
fn only_the_dependencies_of_an_importer_are_its_packages() {
    let record = "lockfileVersion: '9.0'

importers:

  'tools/@odd':
    dependencies:
      left:
        specifier: 1.0.0
    devDependencies:
      '@scope/right':
        specifier: 1.0.0
    optionalDependencies:
      extra:
        specifier: 1.0.0
    dependenciesMeta:
      injected:
        injected: true

  tools/nothing: {}

  \"tools/quoted\":
    dependencies:
      lost:
        specifier: 1.0.0

packages:

  tools/late:
    resolution: {integrity: sha512-a}
";
    let packages = ["left", "@scope/right", "extra"].map(|name| (name, Form::Any));
    let expected = name(&[("tools/@odd", &packages)]);
    assert_eq!(read_pnpm_packages(record), Some(expected));
}

#[test]
fn hoisted_places_written_on_windows_are_understood() {
    let mut named = name(&[("packages/app", &[])]);
    let state = r#"{"hoistedLocations": {"deep@1.0.0": [
        "packages\\app\\node_modules\\@scope\\deep", "packages\\none\\node_modules\\deep"
    ]}}"#;
    add_hoisted_packages(&mut named, state);
    let expected = name(&[("packages/app", &[("@scope/deep", Form::Any)])]);
    assert_eq!(named, expected);
}
