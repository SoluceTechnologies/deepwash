use super::fixtures::{Workshop, set_age};
use super::records::NPM_PROJECT;

fn write_installed_project(workshop: &Workshop, record: &str) {
    workshop.write("app/package.json");
    workshop.write("app/package-lock.json");
    workshop.write("app/node_modules/left/index.js");
    workshop.write("app/node_modules/@scope/right/index.js");
    let record = workshop.write_text(&format!("app/node_modules/{record}"), NPM_PROJECT);
    set_age(&record, 20);
}

fn find_reason(workshop: &Workshop) -> Option<String> {
    let found = workshop.scan();
    let reasons = found.list_reasons(workshop, "app/node_modules");
    assert_eq!(
        found.is_ticked(workshop, "app/node_modules"),
        reasons.is_empty()
    );
    assert!(found.is_offered(workshop, "app/node_modules"));
    reasons.first().map(|reason| (*reason).to_string())
}

#[test]
fn packages_untouched_since_their_installation_are_ticked() {
    for record in [
        ".package-lock.json",
        ".yarn-state.yml",
        ".yarn-integrity",
        ".modules.yaml",
    ] {
        let workshop = Workshop::new();
        write_installed_project(&workshop, record);
        assert_eq!(find_reason(&workshop), None, "{record}");
    }
}

#[test]
fn packages_changed_by_hand_are_unticked() {
    for changed in [
        "left/index.js",
        "@scope/right/lib/added.js",
        ".pnpm/left@1/node_modules/left/index.js",
        ".store/left@1/package/index.js",
        ".bun/left@1/node_modules/left/index.js",
    ] {
        let workshop = Workshop::new();
        write_installed_project(&workshop, ".package-lock.json");
        set_age(&workshop.write(&format!("app/node_modules/{changed}")), 15);
        let reason = find_reason(&workshop).unwrap();
        assert!(
            reason.contains("after the last install"),
            "{changed}: {reason}"
        );
    }
}

#[test]
fn caches_that_tools_keep_among_packages_are_not_changes() {
    let workshop = Workshop::new();
    write_installed_project(&workshop, ".modules.yaml");
    for cache in [
        ".cache/loader/file",
        ".vite/deps/file.js",
        ".pnpm/lock.yaml",
        ".state",
    ] {
        set_age(&workshop.write(&format!("app/node_modules/{cache}")), 15);
    }
    assert_eq!(find_reason(&workshop), None);
}

#[test]
fn packages_without_an_install_record_are_unticked() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/bun.lock");
    workshop.write("app/node_modules/left/index.js");
    workshop.write("app/node_modules/.package-lock.json/file");
    let found = workshop.scan();
    let reasons = found.list_reasons(&workshop, "app/node_modules");
    let is_said = |reason: &&str| reason.contains("it has no install record");
    assert!(reasons.iter().any(is_said), "{reasons:?}");
}

#[test]
fn packages_without_a_lock_file_are_unticked() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/yarn.lock/file");
    workshop.write("app/node_modules/left/index.js");
    workshop.write("app/node_modules/.package-lock.json");
    assert!(find_reason(&workshop).unwrap().contains("no lock file"));
}

#[test]
fn a_file_placed_beside_the_packages_is_a_change() {
    let workshop = Workshop::new();
    write_installed_project(&workshop, ".package-lock.json");
    set_age(&workshop.write("app/node_modules/helper.js"), 10);
    let reason = find_reason(&workshop);
    assert!(reason.is_some_and(|reason| reason.contains("after the last install")));
}
