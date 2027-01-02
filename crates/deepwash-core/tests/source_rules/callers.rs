use std::fs;

use super::sources::{find_repository, list_shipped_sources};

const CLEARS_WITHOUT_A_GUARD: &str = "clear_place";
const ITS_CALLERS: [&str; 2] = ["gate.rs", "other_uninstaller.rs"];

#[test]
fn a_place_is_cleared_without_a_guard_by_two_callers_only() {
    let safety = find_repository().join("crates/deepwash-core/src/safety");
    let mut uses = Vec::new();
    for path in list_shipped_sources() {
        let source = fs::read_to_string(&path).unwrap();
        for _ in source.matches(CLEARS_WITHOUT_A_GUARD) {
            uses.push(path.clone());
        }
    }
    uses.sort();
    let [gate, other_uninstaller] = ITS_CALLERS.map(|name| safety.join(name));
    assert_eq!(uses, [gate.clone(), gate, other_uninstaller]);
}
