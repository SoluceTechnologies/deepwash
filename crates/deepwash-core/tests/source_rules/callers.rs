use std::fs;

use super::sources::{find_repository, list_shipped_sources};

const CLEARS_WITHOUT_A_GUARD: [(&str, &[&str]); 2] = [
    (
        "clear_place",
        &["gate.rs", "gate.rs", "other_uninstaller.rs", "own_file.rs"],
    ),
    (
        "clear_what_is_not_protected",
        &["gate.rs", "gate.rs", "own_file.rs"],
    ),
];

#[test]
fn a_place_is_cleared_without_a_guard_by_its_known_callers_only() {
    let safety = find_repository().join("crates/deepwash-core/src/safety");
    for (clears, callers) in CLEARS_WITHOUT_A_GUARD {
        let mut uses = Vec::new();
        for path in list_shipped_sources() {
            let source = fs::read_to_string(&path).unwrap();
            for _ in source.matches(clears) {
                uses.push(path.clone());
            }
        }
        uses.sort();
        let expected: Vec<_> = callers.iter().map(|name| safety.join(name)).collect();
        assert_eq!(uses, expected, "{clears}");
    }
}
