use super::fixtures::{Workshop, explain_skip};
use crate::safety::System;
use crate::safety::tests::fixtures::link_to_folder;

const NEEDS_PERMISSION: &str = "needs permission: allow Full Disk Access for this terminal in \
                                System Settings, Privacy & Security";
const CONTAINERS: &str = "paths.macos = [
  '~/Library/Containers/org.example/Data/Library/Caches/tool',
  '~/Library/Containers/org.example/Data/web/*/Cache',
  '~/Library/Group Containers/example/cache',
  '~/Library/Caches/tool',
]";

fn prepare(rule: &str) -> Workshop {
    let mut workshop = Workshop::new(&[("tool", rule)]);
    workshop.system = System::MacOs;
    workshop
}

#[test]
fn a_folder_that_macos_hides_needs_permission() {
    let mut workshop = prepare("paths.macos = ['~/Library/Caches/tool', '~/.web/*/Cache']");
    workshop.write("Library/Caches/tool/entry");
    workshop.write(".web/Default/Cache/entry");
    let offered = workshop.scan().items;
    assert_eq!(offered.len(), 2);
    workshop.disk.hidden_by_macos = vec![workshop.path("Library/Caches"), workshop.path(".web")];
    let plan = workshop.scan();
    assert_eq!(workshop.list_places(&plan), [".web", "Library/Caches/tool"]);
    for item in &plan.items {
        assert_eq!(explain_skip(item), NEEDS_PERMISSION);
        assert!(!item.preselected);
    }
    assert!(plan.is_incomplete);
    assert_eq!(plan.notes.len(), 1, "{:?}", plan.notes);
    for item in &offered {
        workshop.refuse(item, NEEDS_PERMISSION);
    }
}

#[test]
fn the_same_refusal_on_another_system_is_no_permission_of_macos() {
    let mut workshop = Workshop::new(&[("tool", super::fixtures::TOOL)]);
    workshop.write(".cache/tool/entry");
    workshop.disk.hidden_by_macos = vec![workshop.path(".cache")];
    let plan = workshop.scan();
    assert!(plan.items.is_empty());
    assert!(plan.is_incomplete);
    assert!(!plan.notes[0].contains("Full Disk"), "{:?}", plan.notes);
}

#[test]
fn a_container_of_another_application_is_not_touched_without_full_disk_access() {
    let mut workshop = prepare(CONTAINERS);
    for cache in [
        "Library/Containers/org.example/Data/Library/Caches/tool",
        "Library/Containers/org.example/Data/web/Default/Cache",
        "Library/Group Containers/example/cache",
        "Library/Caches/tool",
    ] {
        workshop.write(&format!("{cache}/entry"));
    }
    let allowed = workshop.scan();
    assert_eq!(allowed.items.len(), 4);
    assert!(!allowed.is_incomplete);
    for item in &allowed.items {
        workshop.ask_guard(item).unwrap();
    }
    workshop.disk.has_no_full_access = true;
    workshop.disk.looked_at.lock().unwrap().clear();
    let plan = workshop.scan();
    let expected = [
        "Library/Caches/tool",
        "Library/Containers/org.example/Data/Library/Caches/tool",
        "Library/Containers/org.example/Data/web",
        "Library/Group Containers/example/cache",
    ];
    assert_eq!(workshop.list_places(&plan), expected);
    for place in &expected[1..] {
        assert_eq!(explain_skip(&workshop.find(&plan, place)), NEEDS_PERMISSION);
    }
    assert!(workshop.find(&plan, expected[0]).preselected);
    assert!(plan.is_incomplete);
    for item in &allowed.items {
        let is_in_a_container = item.id.contains("Containers");
        assert_eq!(workshop.ask_guard(item).is_err(), is_in_a_container);
    }
    let looked_at = workshop.disk.looked_at.lock().unwrap();
    for path in looked_at.iter() {
        assert!(!path.to_str().unwrap().contains("Containers"), "{path:?}");
    }
}

#[test]
fn a_link_that_leads_into_a_container_needs_permission_too() {
    let mut workshop = prepare("paths.macos = ['~/.linked/*/Cache']");
    workshop.write("Library/Containers/org.example/web/Cache/entry");
    link_to_folder(
        &workshop.path("Library/Containers/org.example"),
        &workshop.path(".linked"),
    );
    workshop.disk.has_no_full_access = true;
    let plan = workshop.scan();
    assert_eq!(explain_skip(&plan.items[0]), NEEDS_PERMISSION);
    assert!(workshop.disk.listed.lock().unwrap().is_empty());
    let looked_at = workshop.disk.looked_at.lock().unwrap();
    for path in looked_at.iter() {
        assert!(!path.to_str().unwrap().contains("Containers"), "{path:?}");
    }
}

#[test]
fn a_place_outside_the_containers_needs_no_full_disk_access() {
    let mut workshop = prepare("paths.macos = ['~/Library/Caches/tool']");
    workshop.write("Library/Caches/tool/entry");
    workshop.disk.has_no_full_access = true;
    let plan = workshop.scan();
    assert!(plan.items[0].preselected);
    assert!(!plan.is_incomplete);
}

#[test]
fn links_that_lead_in_a_circle_end_the_way_to_a_cache() {
    let mut workshop = prepare("paths.macos = ['~/.linked/*/Cache']");
    workshop.disk.has_no_full_access = true;
    link_to_folder(&workshop.path(".other"), &workshop.path(".linked"));
    link_to_folder(&workshop.path(".linked"), &workshop.path(".other"));
    let plan = workshop.scan();
    assert!(plan.items.is_empty());
    assert!(plan.is_incomplete);
}
