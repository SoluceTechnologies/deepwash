use super::fixtures::{Workshop, explain_skip, find_detail, list_reasons};
#[cfg(unix)]
use super::removal::Removal;
#[cfg(unix)]
use crate::journal::Outcome;
use crate::model::{Method, Plan, Risk, Selection, Target, Ticks};
use crate::rules::{Family, RuleBook};
use crate::safety::System;
#[cfg(unix)]
use crate::safety::tests::fixtures::report_not_run;
use crate::safety::tests::fixtures::with_method;

const TRASH_OF_LINUX: &str = ".local/share/Trash";
const TRASH_OF_MACOS: &str = ".Trash";

fn load_book() -> &'static RuleBook {
    RuleBook::load().unwrap()
}

fn open(system: System) -> Workshop {
    Workshop::with_book(load_book(), system)
}

fn read_method(plan: &Plan) -> Method {
    match &plan.items[0].target {
        Target::Path { method, .. } => *method,
        other => panic!("{other:?}"),
    }
}

fn throw_away(workshop: &Workshop, trash: &str) {
    workshop.write(&format!("{trash}/files/letter"));
    workshop.write(&format!("{trash}/info/letter.trashinfo"));
}

#[test]
fn every_rule_that_empties_a_trash_is_data() {
    let rules = load_book().iterate();
    let rules: Vec<_> = rules.filter(|rule| rule.family == Family::Trash).collect();
    assert_eq!(rules.len(), 2);
    for rule in rules {
        assert_eq!(rule.risk, Risk::Data, "{}", rule.id);
        for system in [System::Linux, System::MacOs, System::Windows] {
            assert!(!rule.is_ticked_by_default(system));
        }
    }
}

#[test]
fn emptying_the_trash_is_data_and_needs_its_name() {
    for (system, trash, method) in [
        (System::Linux, TRASH_OF_LINUX, Method::Delete),
        (System::MacOs, TRASH_OF_MACOS, Method::EmptyContents),
    ] {
        let workshop = open(system);
        throw_away(&workshop, trash);
        let plan = workshop.scan();
        assert_eq!(workshop.list_places(&plan), [trash]);
        let item = &plan.items[0];
        assert_eq!((item.risk, item.preselected), (Risk::Data, false));
        assert_eq!(read_method(&plan), method);
        assert!(list_reasons(item)[0].contains("files that you may want back"));
        let mut selection = Selection::preselected(&plan);
        assert!(!selection.holds(item));
        let mut ticks = Ticks::read(&plan, &selection);
        let taken = ticks.tick_without_data(&plan, &mut selection, 0..plan.items.len());
        assert!(taken.is_empty() && !selection.holds(item));
        selection.toggle(&plan, &item.id).unwrap();
        assert!(selection.holds(item) && selection.has_data(&plan));
        workshop.ask_guard(item).unwrap();
        for other in [Method::Delete, Method::EmptyContents, Method::Trash] {
            let changed = with_method(item.clone(), other);
            assert_eq!(workshop.ask_guard(&changed).is_ok(), other == method);
        }
    }
}

#[test]
fn a_home_without_a_trash_lists_none() {
    for system in [System::Linux, System::MacOs, System::Windows] {
        assert!(open(system).scan().items.is_empty(), "{system:?}");
    }
}

#[test]
fn a_trash_that_changed_since_it_was_shown_is_not_emptied() {
    let change = |workshop: &Workshop, trash: &str, added: &str| {
        throw_away(workshop, trash);
        let item = workshop.find_only();
        let shown = find_detail(&item, "In it").unwrap();
        assert!(shown.starts_with(if trash == TRASH_OF_LINUX {
            "1 thing, "
        } else {
            "2 things, "
        }));
        workshop.ask_guard(&item).unwrap();
        workshop.write(&format!("{trash}/{added}"));
        workshop.refuse(&item, "was put in the Trash or taken out of it");
        let again = workshop.find_only();
        workshop.ask_guard(&again).unwrap();
    };
    for added in ["files/new", "info/new.trashinfo"] {
        change(&open(System::Linux), TRASH_OF_LINUX, added);
    }
    change(&open(System::MacOs), TRASH_OF_MACOS, "new");
}

#[test]
fn a_moved_data_folder_moves_the_trash() {
    let mut workshop = open(System::Linux);
    workshop.set_variable("XDG_DATA_HOME", workshop.path(".data"));
    throw_away(&workshop, ".data/Trash");
    assert_eq!(workshop.list_found(), [".data/Trash"]);
}

#[test]
fn without_full_disk_access_the_trash_of_macos_needs_permission() {
    let mut workshop = open(System::MacOs);
    workshop.disk.has_no_full_access = true;
    assert!(workshop.scan().items.is_empty());
    throw_away(&workshop, TRASH_OF_MACOS);
    let plan = workshop.scan();
    assert_eq!(workshop.list_places(&plan), [TRASH_OF_MACOS]);
    assert!(explain_skip(&plan.items[0]).contains("Full Disk Access"));
    assert!(plan.is_incomplete);
    assert!(workshop.disk.listed.lock().unwrap().is_empty());
    let mut hidden = open(System::MacOs);
    hidden.disk.hidden_by_macos = vec![hidden.path(TRASH_OF_MACOS)];
    throw_away(&hidden, TRASH_OF_MACOS);
    let plan = hidden.scan();
    assert!(explain_skip(&plan.items[0]).contains("Full Disk Access"));
}

#[cfg(unix)]
#[test]
fn an_emptied_trash_loses_its_files_and_notes_together() {
    let trash = if cfg!(target_os = "macos") {
        TRASH_OF_MACOS
    } else {
        TRASH_OF_LINUX
    };
    let mut removal = Removal::prepare(load_book(), System::CURRENT);
    throw_away(&removal.workshop, trash);
    let beside = removal.workshop.write(&format!("{trash}-beside/letter"));
    let place = removal.workshop.path(trash);
    let applied = removal.remove(|plan| {
        let mut selection = Selection::default();
        selection.toggle(plan, &plan.items[0].id).unwrap();
        selection
    });
    let (outcome, freed) = applied.outcomes.values().next().unwrap();
    assert_eq!(*outcome, Outcome::Removed);
    assert!(freed.known_bytes() > 0);
    if cfg!(target_os = "macos") {
        let left = std::fs::read_dir(&place).unwrap().count();
        assert_eq!(left, 0, "the folder itself must stay, and nothing in it");
    } else {
        assert!(!place.exists());
    }
    assert!(beside.exists());
}

#[cfg(unix)]
#[test]
fn a_trash_that_cannot_be_listed_is_not_shown_as_empty() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    let workshop = open(System::Linux);
    throw_away(&workshop, TRASH_OF_LINUX);
    let files = workshop.path(&format!("{TRASH_OF_LINUX}/files"));
    set_permissions(&files, Permissions::from_mode(0o000)).unwrap();
    let can_read_anyway = std::fs::read_dir(&files).is_ok();
    let item = workshop.find_only();
    set_permissions(&files, Permissions::from_mode(0o700)).unwrap();
    if can_read_anyway {
        return report_not_run("this account reads every folder");
    }
    let shown = find_detail(&item, "In it").unwrap();
    assert!(
        shown.starts_with("things that cannot be counted, 1 note, "),
        "{shown}"
    );
    workshop.refuse(&item, "was put in the Trash or taken out of it");
}
