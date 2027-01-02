use super::fixtures::{Workshop, find_detail, list_reasons, read_book, write_rule};
use crate::exec::entries_fixtures::{SharedCaches, set_mode};
use crate::exec::owner_fixtures::MadeUpSystem;
use crate::model::{Plan, Risk, Size};
use crate::safety::System;

fn prepare() -> (Workshop, SharedCaches) {
    let rule = write_rule(
        "system-caches",
        "risk = 'costly'\ncaution = 'it is made again'\nowner = 'system-caches'",
    );
    let mut workshop = Workshop::with_book(read_book(&[rule]), System::MacOs);
    let system = MadeUpSystem::at(&workshop.outside("system"), &workshop.home);
    let caches = SharedCaches::inside(system);
    workshop.owner_tools = caches.tools();
    (workshop, caches)
}

fn list_notes(plan: &Plan) -> String {
    plan.notes.join("\n")
}

#[test]
fn each_entry_is_an_item_that_sudo_removes_and_is_never_ticked() {
    let (workshop, caches) = prepare();
    let entry = caches.plant("com.example.tool");
    caches.plant("other");
    let plan = workshop.scan();
    assert_eq!(plan.items.len(), 2);
    let item = workshop.find(&plan, "outside/system/Library/Caches/com.example.tool");
    let fingerprint = caches.read_fingerprint("com.example.tool");
    assert_eq!(
        item.id,
        format!("owner:system-caches:com.example.tool:{fingerprint}")
    );
    assert_eq!(item.label, entry.to_str().unwrap());
    assert!(!item.preselected && item.risk == Risk::Costly);
    assert!(matches!(item.size, Size::Exact(20_000..)), "{item:?}");
    assert_eq!(find_detail(&item, "Rights"), Some("administrator"));
    assert!(list_reasons(&item).contains(&"it needs the rights of the administrator"));
    let program = caches.system.in_root("usr/local/bin/deepwash");
    let words = ["sudo", "-H", program.to_str().unwrap()];
    let words = words.into_iter().chain([
        "elevated",
        "system-caches",
        "--expect",
        fingerprint.as_str(),
    ]);
    let words: Vec<&str> = words.collect();
    assert_eq!(item.target.find_command_line().unwrap(), words);
    assert_eq!(
        find_detail(&item, "Command"),
        Some(words.join(" ").as_str())
    );
    assert_eq!(find_detail(&item, "Path"), entry.to_str());
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn the_guard_refuses_an_entry_that_changed_since_it_was_shown() {
    let (workshop, caches) = prepare();
    let entry = caches.plant("tool");
    let item = workshop.find_only();
    set_mode(&entry.join("one"), 0o666);
    workshop.refuse(&item, "no longer what was shown");
    set_mode(&entry.join("one"), 0o644);
    workshop.ask_guard(&item).unwrap();
    std::fs::rename(&entry, caches.system.in_root("old")).unwrap();
    caches.plant("tool");
    workshop.refuse(&item, "no longer what was shown");
}

#[test]
fn what_is_left_alone_is_counted_in_a_note() {
    let (workshop, caches) = prepare();
    set_mode(&caches.plant("open"), 0o777);
    let plan = workshop.scan();
    assert!(plan.items.is_empty() && !plan.is_incomplete);
    let notes = list_notes(&plan);
    assert!(notes.contains("1 of the things in"), "{notes}");
}

#[test]
fn a_program_that_the_account_can_change_is_named_and_offers_nothing() {
    let (workshop, caches) = prepare();
    caches.plant("tool");
    set_mode(&caches.system.in_root("usr/local/bin/deepwash"), 0o775);
    let plan = workshop.scan();
    assert!(plan.items.is_empty() && !plan.is_incomplete);
    let notes = list_notes(&plan);
    assert!(
        notes.contains("is not started as the administrator"),
        "{notes}"
    );
}
