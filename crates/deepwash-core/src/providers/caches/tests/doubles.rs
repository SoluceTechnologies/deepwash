use std::fs;

use super::fixtures::Workshop;
use crate::platform::MadeUpProgram;
use crate::safety::tests::fixtures::link_to_folder;

const TWO_PLACES: &str = "paths.linux = ['~/.tool/versions/*', '~/.local/share/tool/versions/*']
versions = { current = { linux = '~/.tool/current' } }";

#[test]
fn versions_reached_through_two_places_are_counted_once() {
    let workshop = Workshop::new(&[("tool", TWO_PLACES)]);
    for version in ["1", "2", "3"] {
        workshop.write(&format!(".local/share/tool/versions/{version}/entry"));
    }
    let real = workshop.path(".local/share/tool");
    link_to_folder(&real, &workshop.path(".tool"));
    link_to_folder(&real.join("versions/1"), &real.join("current"));
    assert_eq!(workshop.list_found(), [".local/share/tool/versions/2"]);
}

#[test]
fn every_folder_that_bears_a_kept_number_stays() {
    let mut workshop = Workshop::new(&[("tool", TWO_PLACES)]);
    for version in ["v3", "3", "3.0", "v2", "2", "1", "v1", "0.9"] {
        workshop.write(&format!(".tool/versions/{version}/entry"));
    }
    let old = ["0.9", "1", "v1"].map(|version| format!(".tool/versions/{version}"));
    assert_eq!(workshop.list_found(), old);
    link_to_folder(
        &workshop.path(".tool/versions/3"),
        &workshop.path(".tool/current"),
    );
    assert_eq!(workshop.list_found(), old);
    fs::remove_file(workshop.path(".tool/current"))
        .or_else(|_| fs::remove_dir(workshop.path(".tool/current")))
        .unwrap();
    let mut program = MadeUpProgram::named("tool");
    program.working_folder = Some(workshop.path(".tool/versions/1"));
    workshop.programs = vec![program];
    let old = ["0.9", "2", "v2"].map(|version| format!(".tool/versions/{version}"));
    assert_eq!(workshop.list_found(), old);
}

#[test]
fn what_one_rule_keeps_stays_for_all() {
    let versions = "paths.linux = ['~/.tool/versions/*']\nversions = {}";
    let keeping = "paths.linux = ['~/.tool/versions/*']\nkeep = ['2', '3', 'stable']";
    let all = "paths.linux = ['~/.linked/*']";
    for careful in [versions, keeping] {
        for rules in [
            [("careful", careful), ("all", all)],
            [("all", all), ("careful", careful)],
        ] {
            let workshop = Workshop::new(&rules);
            for version in ["1", "2", "3", "stable"] {
                workshop.write(&format!(".tool/versions/{version}/entry"));
            }
            let real = workshop.path(".tool/versions");
            link_to_folder(&real, &workshop.path(".linked"));
            let item = workshop.find_only();
            assert_eq!(item.find_path().unwrap(), real.join("1"));
            workshop.ask_guard(&item).unwrap();
            if careful == versions {
                fs::remove_dir_all(real.join("3")).unwrap();
                workshop.refuse(&item, "must stay");
            }
        }
    }
}

#[test]
fn what_stays_is_not_listed_even_when_the_program_of_another_rule_runs() {
    let all = "paths.linux = ['~/.linked/*']\nskip_if_running = ['tool']";
    let versions = "paths.linux = ['~/.tool/*']\nversions = {}";
    let mut workshop = Workshop::new(&[("all", all), ("versions", versions)]);
    for version in ["1", "2", "3"] {
        workshop.write(&format!(".tool/{version}/entry"));
    }
    link_to_folder(&workshop.path(".tool"), &workshop.path(".linked"));
    workshop.programs = vec![MadeUpProgram::named("tool")];
    assert_eq!(workshop.list_found(), [".tool/1"]);
}
