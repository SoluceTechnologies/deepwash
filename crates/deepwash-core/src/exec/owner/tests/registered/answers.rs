use crate::exec::owner::registered::codes::{asks_for_a_restart, explain_what_touched_nothing};
use crate::exec::owner::registered::families::compare_families;
use crate::platform::StorePackage;

#[test]
fn a_code_of_windows_installer_tells_what_it_did() {
    for (code, needs_a_restart, touched_nothing) in [
        (0, false, false),
        (3010, true, false),
        (1641, true, false),
        (1602, false, false),
        (1603, false, false),
        (1605, false, true),
        (1618, false, true),
    ] {
        assert_eq!(asks_for_a_restart(code), needs_a_restart, "{code}");
        let explained = explain_what_touched_nothing(code);
        assert_eq!(explained.is_some(), touched_nothing, "{code}");
    }
}

fn describe(name: &str, version: u32, is_an_application: bool) -> StorePackage {
    StorePackage {
        family: format!("{name}_8wekyb3d8bbwe"),
        full_name: format!("{name}_{version}.0.0.0_x64__8wekyb3d8bbwe"),
        is_an_application,
        ..StorePackage::default()
    }
}

#[test]
fn an_update_of_another_store_application_is_not_a_removal() {
    let before = [
        describe("Draw", 1, true),
        describe("Notes", 1, true),
        describe("Framework", 1, false),
    ];
    let removed = &before[0].full_name;
    let updated = compare_families(&before, &[describe("Notes", 2, true)], removed);
    assert!(!updated.is_still_there);
    assert!(updated.others.is_empty(), "{updated:?}");
    let more = compare_families(&before, &[], removed);
    assert_eq!(more.others, ["Notes_8wekyb3d8bbwe"]);
    let updated_itself = compare_families(&before, &[describe("Draw", 2, true)], removed);
    assert!(updated_itself.is_still_there);
}
