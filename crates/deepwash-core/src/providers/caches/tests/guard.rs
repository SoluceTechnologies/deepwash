use std::fs;

use super::fixtures::{TOOL, Workshop, read_book, set_age, write_rule};
use crate::model::{Filters, Target};
use crate::platform::MadeUpProgram;
use crate::safety::Guard;
use crate::safety::tests::fixtures::link_to_folder;

#[test]
fn a_program_started_after_the_scan_stops_the_removal() {
    let rule = format!("{TOOL}\nskip_if_running = ['tool']");
    let mut workshop = Workshop::new(&[("tool", &rule)]);
    workshop.write(".cache/tool/entry");
    let item = workshop.find_only();
    workshop.ask_guard(&item).unwrap();
    workshop.programs = vec![MadeUpProgram::named("tool")];
    workshop.refuse(&item, "tool is running. Close it");
    workshop.programs.clear();
    workshop.ask_guard(&item).unwrap();
    workshop.are_programs_unknown = true;
    workshop.refuse(&item, "could not be listed");
}

#[test]
fn the_guard_looks_only_at_the_item_that_it_is_asked_about() {
    let workshop = Workshop::new(&[("tool", "paths.linux = ['~/.tool/*/Cache', '~/.other/*']")]);
    for number in 0..1_000 {
        workshop.write(&format!(".tool/{number}/Cache/entry"));
    }
    let plan = workshop.scan();
    let item = workshop.find(&plan, ".tool/500/Cache");
    workshop.disk.looked_at.lock().unwrap().clear();
    workshop.disk.listed.lock().unwrap().clear();
    workshop.ask_guard(&item).unwrap();
    assert!(workshop.disk.listed.lock().unwrap().is_empty());
    let looks = workshop.disk.looked_at.lock().unwrap().len();
    assert!(looks < 20, "{looks}");
}

#[test]
fn a_rule_that_no_longer_matches_is_refused() {
    let mut workshop = Workshop::new(&[("tool", "paths.linux = ['~/.tool/*/Cache']")]);
    workshop.write(".tool/one/Cache/entry");
    let item = workshop.find_only();
    let rules = [
        ("tool", "paths.linux = ['~/.tool/*/Code Cache']"),
        ("tool", "paths.macos = ['~/.tool/*/Cache']"),
        ("other", "paths.linux = ['~/.tool/*/Cache']"),
        ("tool", "paths.linux = ['~/.tool/one/Cache']"),
    ];
    for (id, lines) in rules {
        workshop.rules = read_book(&[write_rule(id, lines)]);
        workshop.refuse(&item, "cleanup rule");
    }
}

#[test]
fn an_item_without_a_known_rule_is_refused() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    let mut item = workshop.find_only();
    item.details.clear();
    workshop.refuse(&item, "cleanup rule");
}

#[test]
fn another_place_root_or_identity_than_the_one_found_is_refused() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    workshop.write("Documents/letter");
    let item = workshop.find_only();
    for change in 0..3 {
        let mut changed = item.clone();
        let Target::Path {
            path,
            root,
            identity,
            ..
        } = &mut changed.target
        else {
            panic!("{item:?}");
        };
        match change {
            0 => *path = workshop.path("Documents"),
            1 => *root = workshop.home.clone(),
            _ => identity.file += 1,
        }
        workshop.refuse(&changed, "cleanup rule");
    }
}

#[test]
fn a_cache_folder_replaced_by_a_link_is_refused() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    let item = workshop.find_only();
    fs::rename(workshop.path(".cache/tool"), workshop.path("moved")).unwrap();
    link_to_folder(&workshop.path("moved"), &workshop.path(".cache/tool"));
    workshop.refuse(&item, "is a link");
    fs::rename(workshop.path(".cache"), workshop.path("elsewhere")).unwrap();
    workshop.refuse(&item, "cleanup rule");
}

#[test]
fn a_proof_removed_after_the_scan_is_refused() {
    let rule = "paths.linux = ['~/.cache/tool/pages']\nproof = ['index']
moved_by = { variable = 'TOOL_CACHE', replaces = { linux = '~/.cache/tool' } }";
    let mut workshop = Workshop::new(&[("tool", rule)]);
    workshop.write("moved/pages/entry");
    let proof = workshop.write("moved/index");
    workshop.set_variable("TOOL_CACHE", workshop.path("moved"));
    let item = workshop.find_only();
    workshop.ask_guard(&item).unwrap();
    fs::remove_file(proof).unwrap();
    workshop.refuse(&item, "TOOL_CACHE");
    workshop.write("moved/index");
    workshop.ask_guard(&item).unwrap();
    workshop.variables.clear();
    workshop.refuse(&item, "cleanup rule");
}

#[test]
fn a_cache_used_meanwhile_and_ticked_by_the_scan_is_refused() {
    let workshop = Workshop::new(&[("tool", &format!("{TOOL}\nmin_age_days = 10"))]);
    let file = workshop.write(".cache/tool/entry");
    let mut item = workshop.find_only();
    assert!(item.preselected);
    workshop.ask_guard(&item).unwrap();
    set_age(&file, 1);
    workshop.refuse(&item, "changed in the last 10 days");
    item.preselected = false;
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn an_item_ticked_by_the_scan_is_refused_when_its_rule_is_costly() {
    let mut workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    let item = workshop.find_only();
    let costly = format!("{TOOL}\nrisk = 'costly'\ncaution = 'Slow to download'");
    workshop.rules = read_book(&[write_rule("tool", &costly)]);
    workshop.refuse(&item, "Slow to download");
}

#[test]
fn a_version_that_became_current_is_refused() {
    let rule = "paths.linux = ['~/.tool/versions/*']
versions = { current = { linux = '~/.tool/current' } }";
    let mut workshop = Workshop::new(&[("tool", rule)]);
    for version in ["1", "2", "3"] {
        workshop.write(&format!(".tool/versions/{version}/entry"));
    }
    let item = workshop.find_only();
    workshop.ask_guard(&item).unwrap();
    link_to_folder(
        &workshop.path(".tool/versions/1"),
        &workshop.path(".tool/current"),
    );
    workshop.refuse(&item, "version");
    fs::remove_file(workshop.path(".tool/current"))
        .or_else(|_| fs::remove_dir(workshop.path(".tool/current")))
        .unwrap();
    let mut program = MadeUpProgram::named("tool");
    program.working_folder = Some(workshop.path(".tool/versions/1"));
    workshop.programs = vec![program];
    workshop.refuse(&item, "version");
    workshop.programs.clear();
    fs::remove_dir_all(workshop.path(".tool/versions/2")).unwrap();
    workshop.refuse(&item, "version");
}

#[test]
fn filters_are_asked_again() {
    let mut workshop = Workshop::new(&[("tool", TOOL)]);
    let file = workshop.write(".cache/tool/entry");
    let item = workshop.find_only();
    let (size, age) = (1, 10);
    workshop.filters = Filters {
        min_size: Some(size),
        older_than: Some(age),
    };
    workshop.ask_guard(&item).unwrap();
    set_age(&file, 1);
    workshop.refuse(&item, "the size or the age");
    workshop.filters = Filters {
        min_size: Some(1 << 30),
        older_than: None,
    };
    workshop.refuse(&item, "the size or the age");
}

#[test]
fn a_cancelled_check_says_so() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/entry");
    let mut item = workshop.find_only();
    let guard = workshop.guard();
    guard.cancel.cancel();
    for is_ticked_by_the_scan in [true, false] {
        item.preselected = is_ticked_by_the_scan;
        let answer = workshop.with_surroundings(|surroundings| guard.check(&item, surroundings));
        let reason = answer.unwrap_err().to_string();
        assert_eq!(reason, "the run was stopped before this could be checked");
    }
}

#[test]
fn the_real_guard_refuses_an_item_of_another_home() {
    let workshop = Workshop::new(&[("tool", "paths.linux = ['~/.made-up-by-deepwash/x']")]);
    workshop.write(".made-up-by-deepwash/x/entry");
    let item = workshop.find_only();
    let mut guard = workshop.guard();
    guard.dirs.home = workshop.outside("");
    assert!(guard.still_ok(&item).unwrap_err().contains("cleanup rule"));
}

#[test]
fn a_folder_that_many_rules_share_is_resolved_once_for_an_item() {
    let lines = (0..40).map(|number| {
        let path = format!("paths.linux = ['~/.cache/tool-{number}']");
        (format!("tool-{number}"), path)
    });
    let lines: Vec<(String, String)> = lines.collect();
    let rules: Vec<(&str, &str)> = lines.iter().map(|(id, line)| (&**id, &**line)).collect();
    let workshop = Workshop::new(&rules);
    workshop.write(".cache/tool-7/entry");
    let item = workshop.find_only();
    let shared = workshop.path(".cache");
    let count = || {
        let looked_at = workshop.disk.looked_at.lock().unwrap();
        looked_at.iter().filter(|path| **path == shared).count()
    };
    let before = count();
    workshop.ask_guard(&item).unwrap();
    assert!(count() - before <= 3, "{}", count() - before);
}
