use super::fixtures::{Workshop, set_age};
use super::records::{NPM, NPM_PROJECT, PNPM};
use super::workspaces::{PACKAGES, write_npm_workspace, write_pnpm_workspace};

const TOP: &str = "app/node_modules";
const SET_ASIDE: [(&str, &str); 4] = [
    (".ignored/left/index.js", ".ignored"),
    (".ignored/@scope/right/index.js", ".ignored"),
    (".ignored_left/index.js", ".ignored_left"),
    ("@scope/.ignored_right/index.js", "@scope/.ignored_right"),
];

fn write_project(workshop: &Workshop, lock_file: &str, record: &str) {
    workshop.write("app/package.json");
    workshop.write(&format!("app/{lock_file}"));
    workshop.write(&format!("{TOP}/left/index.js"));
    let record = workshop.write_text(&format!("{TOP}/{record}"), NPM_PROJECT);
    set_age(&record, 20);
}

fn assert_unticked_and_refused(workshop: &Workshop, relative: &str, created: &str, name: &str) {
    let found = workshop.scan();
    let ticked = found.get(workshop, relative);
    assert!(ticked.preselected, "{relative} is not ticked at first");
    workshop.write(&format!("{relative}/{created}"));
    let found = workshop.scan();
    assert!(!found.is_ticked(workshop, relative), "{created} is ticked");
    let reasons = found.list_reasons(workshop, relative);
    let expected = format!("it holds '{name}', which pnpm set aside");
    assert!(
        reasons.len() == 1 && reasons[0].starts_with(&expected),
        "{created}: {reasons:?}"
    );
    let refusal = workshop.ask_guard(ticked).unwrap_err();
    assert!(refusal.starts_with(&expected), "{refusal}");
}

#[test]
fn what_pnpm_set_aside_unticks_the_top_folder_of_every_tool() {
    for (lock_file, record) in [
        ("pnpm-lock.yaml", ".modules.yaml"),
        ("package-lock.json", ".package-lock.json"),
        ("yarn.lock", ".yarn-state.yml"),
    ] {
        for (created, name) in SET_ASIDE {
            let workshop = Workshop::new();
            write_project(&workshop, lock_file, record);
            assert_unticked_and_refused(&workshop, TOP, created, name);
        }
    }
}

#[test]
fn what_pnpm_set_aside_unticks_a_member() {
    for (created, name) in SET_ASIDE {
        let workshop = Workshop::new();
        write_pnpm_workspace(&workshop, PNPM);
        assert_unticked_and_refused(&workshop, PACKAGES, created, name);
        let workshop = Workshop::new();
        write_npm_workspace(&workshop, NPM);
        assert_unticked_and_refused(&workshop, PACKAGES, created, name);
    }
}

#[test]
fn names_that_only_resemble_what_pnpm_sets_aside_change_nothing() {
    let workshop = Workshop::new();
    write_project(&workshop, "pnpm-lock.yaml", ".modules.yaml");
    for created in [".ignored-builds", ".ignore", "left/.ignored_file"] {
        workshop.write(&format!("{TOP}/{created}"));
    }
    workshop.write("rust/Cargo.toml");
    workshop.write("rust/target/.ignored_output");
    let found = workshop.scan();
    assert!(found.is_ticked(&workshop, TOP));
    assert!(found.is_ticked(&workshop, "rust/target"));
}
