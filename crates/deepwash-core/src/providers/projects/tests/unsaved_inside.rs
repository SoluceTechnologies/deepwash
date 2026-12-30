use super::fixtures::{Workshop, set_age};
use super::records::NPM_PROJECT;
use crate::model::{Item, Risk};

const PACKAGES: &str = "app/node_modules";

fn write_npm_project() -> Workshop {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/package-lock.json");
    let record = workshop.write_text("app/node_modules/.package-lock.json", NPM_PROJECT);
    set_age(&record, 25);
    workshop.write("app/node_modules/left/index.js");
    workshop
}

fn assert_becomes_data(workshop: &Workshop, place: &str, change: impl Fn(), expected: &str) {
    let before = workshop.scan().get(workshop, place).clone();
    assert!(before.preselected, "{place}");
    assert_eq!(before.risk, Risk::Safe);
    change();
    let found = workshop.scan();
    let now = found.get(workshop, place);
    assert_eq!(now.risk, Risk::Data, "{expected}");
    assert!(!now.preselected);
    let reasons = found.list_reasons(workshop, place);
    assert!(reasons[0].contains(expected), "{reasons:?}");
    workshop.ask_guard(now).unwrap();
    for preselected in [true, false] {
        let shown_as_safe = Item {
            preselected,
            ..before.clone()
        };
        let refusal = workshop.ask_guard(&shown_as_safe).unwrap_err();
        assert!(refusal.contains(expected), "{refusal}");
    }
}

#[test]
fn a_repository_found_inside_makes_the_folder_data() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    let clone = || {
        workshop.write("app/target/clone/never-committed.txt");
        workshop.write("app/target/clone/.git/HEAD");
    };
    assert_becomes_data(&workshop, "app/target", clone, "Git repository");
}

#[test]
fn packages_that_no_installation_would_bring_back_make_the_folder_data() {
    let changes = [
        ("handmade/index.js", 30, "does not name"),
        (".ignored/left/index.js", 30, "set aside"),
        ("left/index.js", 20, "after the last install"),
    ];
    for (file, age, expected) in changes {
        let workshop = write_npm_project();
        let change = || set_age(&workshop.write(&format!("{PACKAGES}/{file}")), age);
        assert_becomes_data(&workshop, PACKAGES, change, expected);
    }
}

#[test]
fn an_ordinary_doubt_found_while_measuring_leaves_the_risk() {
    let workshop = write_npm_project();
    std::fs::remove_file(workshop.path("app/node_modules/.package-lock.json")).unwrap();
    workshop.write("recent/Cargo.toml");
    set_age(&workshop.write("recent/target/output"), 1);
    let found = workshop.scan();
    for place in [PACKAGES, "recent/target"] {
        assert!(!found.is_ticked(&workshop, place));
        assert_eq!(found.get(&workshop, place).risk, Risk::Safe, "{place}");
    }
}
