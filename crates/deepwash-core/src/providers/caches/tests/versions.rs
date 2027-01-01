use std::fs;
use std::path::Path;

use super::fixtures::{Workshop, explain_skip};
use crate::platform::MadeUpProgram;
use crate::providers::caches::versions::is_version;
use crate::safety::tests::fixtures::link_to_folder;

const VERSIONS: &str = "paths.linux = ['~/.tool/versions/*']\nversions = {}";
const CURRENT: &str = "paths.linux = ['~/.tool/versions/*']
versions = { current = { linux = '~/.local/bin/tool' } }";

fn plant(workshop: &Workshop, names: &[&str]) {
    for name in names {
        workshop.write(&format!(".tool/versions/{name}/bin/tool"));
    }
}

fn link_current(workshop: &Workshop, target: impl AsRef<Path>) {
    let link = workshop.path(".local/bin/tool");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    let _ = fs::remove_file(&link).or_else(|_| fs::remove_dir(&link));
    link_to_folder(target.as_ref(), &link);
}

fn list_offered(workshop: &Workshop) -> Vec<String> {
    let plan = workshop.scan();
    for item in &plan.items {
        workshop.ask_guard(item).unwrap();
    }
    let places = workshop.list_places(&plan);
    places
        .iter()
        .map(|place| place.replace(".tool/versions/", ""))
        .collect()
}

fn run_inside(workshop: &mut Workshop, version: &str) {
    let mut program = MadeUpProgram::named("tool");
    program.file = Some(workshop.path(&format!(".tool/versions/{version}/bin/tool")));
    workshop.programs.push(program);
}

#[test]
fn versions_keep_the_current_the_running_and_the_newest_other() {
    let mut workshop = Workshop::new(&[("tool", CURRENT)]);
    plant(&workshop, &["1.2", "1.9", "1.10", "1.11", "v2.0"]);
    link_current(&workshop, workshop.path(".tool/versions/1.9"));
    assert_eq!(list_offered(&workshop), ["1.10", "1.11", "1.2"]);
    run_inside(&mut workshop, "1.2");
    assert_eq!(list_offered(&workshop), ["1.10", "1.11"]);
    run_inside(&mut workshop, "v2.0");
    assert_eq!(list_offered(&workshop), ["1.10"]);
}

#[test]
fn without_a_current_version_the_two_newest_stay() {
    for rule in [VERSIONS, CURRENT] {
        let mut workshop = Workshop::new(&[("tool", rule)]);
        plant(
            &workshop,
            &["9", "10.0", "10.0.1", "0.99999999999999999999999"],
        );
        let old = ["0.99999999999999999999999", "9"];
        assert_eq!(list_offered(&workshop), old);
        run_inside(&mut workshop, "9");
        assert_eq!(list_offered(&workshop), [old[0], "10.0"]);
    }
}

#[test]
fn a_name_that_is_no_version_stays() {
    let workshop = Workshop::new(&[("tool", VERSIONS)]);
    let others = ["stable", "1.0-beta", "v", "1..2", ".5", "V1.0", "1.0 2"];
    plant(&workshop, &others);
    plant(&workshop, &["1.0", "1.1", "1.2"]);
    assert_eq!(list_offered(&workshop), ["1.0"]);
    for name in ["1", "1.0", "v1.0", "001.2.3"] {
        assert!(is_version(Path::new(name)), "{name}");
    }
    for name in others.into_iter().chain(["5.", "", "vv1", "1.\u{0661}"]) {
        assert!(!is_version(Path::new(name)), "{name}");
    }
}

#[test]
fn a_version_may_be_one_file() {
    let workshop = Workshop::new(&[("tool", VERSIONS)]);
    for name in ["2.1.3", "2.1.20", "2.1.100"] {
        workshop.write(&format!(".tool/versions/{name}"));
    }
    assert_eq!(list_offered(&workshop), ["2.1.3"]);
}

#[test]
fn versions_are_chosen_for_each_parent_folder() {
    let rule = "paths.linux = ['~/.tool/*/versions/*']\nversions = {}";
    let workshop = Workshop::new(&[("tool", rule)]);
    for (tool, versions) in [("a", ["1", "2", "3"]), ("b", ["7", "8", "9"])] {
        for version in versions {
            workshop.write(&format!(".tool/{tool}/versions/{version}/entry"));
        }
    }
    let expected = [".tool/a/versions/1", ".tool/b/versions/7"];
    assert_eq!(workshop.list_found(), expected);
}

#[test]
fn current_may_lead_into_a_version_through_another_link_or_by_a_relative_path() {
    let workshop = Workshop::new(&[("tool", CURRENT)]);
    plant(&workshop, &["1", "2", "3", "4"]);
    let versions = workshop.path(".tool/versions");
    link_to_folder(&versions.join("1"), &versions.join("stable"));
    for target in [
        versions.join("1"),
        versions.join("1/bin"),
        versions.join("1/bin/gone"),
        versions.join("stable"),
        versions.join("stable/bin"),
        versions.join("1/../1"),
        "../../.tool/versions/1".into(),
    ] {
        link_current(&workshop, &target);
        assert_eq!(list_offered(&workshop), ["2", "3"], "{}", target.display());
    }
}

#[test]
fn a_current_that_leads_to_no_version_counts_as_none() {
    let workshop = Workshop::new(&[("tool", CURRENT)]);
    plant(&workshop, &["1", "2", "3"]);
    link_current(&workshop, workshop.path("elsewhere"));
    assert_eq!(list_offered(&workshop), ["1"]);
}

#[test]
fn a_current_that_cannot_be_read_offers_nothing() {
    let mut workshop = Workshop::new(&[("tool", CURRENT)]);
    plant(&workshop, &["1", "2", "3", "stable"]);
    link_current(&workshop, workshop.path(".tool/versions/3"));
    let item = workshop.find_only();
    let assert_closed = |workshop: &Workshop| {
        let plan = workshop.scan();
        assert_eq!(plan.items.len(), 3);
        for item in &plan.items {
            assert!(explain_skip(item).contains("version in use"), "{item:?}");
            assert!(!item.preselected);
        }
        workshop.refuse(&item, "version in use");
    };
    workshop.disk.denied = vec![workshop.path(".local/bin")];
    assert_closed(&workshop);
    workshop.disk.denied.clear();
    workshop.ask_guard(&item).unwrap();
    let link = workshop.path(".local/bin/tool");
    fs::remove_file(&link)
        .or_else(|_| fs::remove_dir(&link))
        .unwrap();
    workshop.write(".local/bin/tool");
    assert_closed(&workshop);
}

#[test]
fn the_link_to_the_current_version_moves_with_its_versions() {
    let rule = "paths.linux = ['~/.tool/versions/*']
moved_by = { variable = 'TOOL_HOME', replaces = { linux = '~/.tool' } }
versions = { current = { linux = '~/.tool/current' } }";
    let mut workshop = Workshop::new(&[("tool", rule)]);
    plant(&workshop, &["1", "2", "3"]);
    fs::rename(workshop.path(".tool"), workshop.outside("moved")).unwrap();
    workshop.set_variable("TOOL_HOME", workshop.outside("moved"));
    link_to_folder(
        &workshop.outside("moved/versions/1"),
        &workshop.outside("moved/current"),
    );
    assert_eq!(workshop.list_found(), ["outside/moved/versions/2"]);
}
