use super::fixtures::{Workshop, set_age};
use super::records::{NPM, NPM_LINKED, NPM_PROJECT, PNPM, PNPM_FETCHED};
use super::workspaces::{
    LEFT_OUT, PACKAGES, write_npm_workspace, write_pnpm_workspace, write_record,
};
use crate::safety::tests::fixtures::link_to_folder;

const TOP: &str = "mono/node_modules";

type WorkspaceWriter = fn(&Workshop);

const TOOLS: [WorkspaceWriter; 2] = [
    |workshop| write_npm_workspace(workshop, NPM),
    |workshop| write_pnpm_workspace(workshop, PNPM),
];

fn assert_ticked(workshop: &Workshop, relative: &str) {
    let found = workshop.scan();
    let reasons = found.list_reasons(workshop, relative);
    assert!(
        found.is_ticked(workshop, relative),
        "{relative}: {reasons:?}"
    );
    workshop.ask_guard(found.get(workshop, relative)).unwrap();
}

fn assert_unnamed(workshop: &Workshop, relative: &str, name: &str) {
    let found = workshop.scan();
    assert!(!found.is_ticked(workshop, relative), "{name} is ticked");
    let reasons = found.list_reasons(workshop, relative);
    let expected = format!("it holds '{name}', which the install record does not name");
    assert!(
        reasons.len() == 1 && reasons[0].starts_with(&expected),
        "{name}: {reasons:?}"
    );
}

fn replace_packages(workshop: &Workshop, relative: &str, package: &str) {
    std::fs::remove_dir_all(workshop.path(relative)).unwrap();
    workshop.write(&format!("{relative}/{package}/index.js"));
}

#[test]
fn a_member_that_a_linked_or_fetched_installation_only_names_is_unticked() {
    let tools: [WorkspaceWriter; 2] = [
        |workshop| write_npm_workspace(workshop, NPM_LINKED),
        |workshop| write_pnpm_workspace(workshop, PNPM_FETCHED),
    ];
    for write in tools {
        let workshop = Workshop::new();
        write(&workshop);
        replace_packages(&workshop, LEFT_OUT, "hand");
        assert_unnamed(&workshop, LEFT_OUT, "hand");
    }
}

#[test]
fn one_unknown_name_unticks_the_packages_of_a_member() {
    for write in TOOLS {
        for (created, name) in [
            ("hand/index.js", "hand"),
            ("@scope/hand/index.js", "@scope/hand"),
            ("@scope/.hidden/index.js", "@scope/.hidden"),
            ("notes.txt", "notes.txt"),
            ("Left2/index.js", "Left2"),
            ("turned\u{202E}around/index.js", "turned%E2%80%AEaround"),
        ] {
            let workshop = Workshop::new();
            write(&workshop);
            workshop.write(&format!("{PACKAGES}/{created}"));
            assert_unnamed(&workshop, PACKAGES, name);
        }
    }
}

#[test]
fn a_name_in_another_letter_case_is_unknown() {
    for write in TOOLS {
        let workshop = Workshop::new();
        write(&workshop);
        replace_packages(&workshop, PACKAGES, "LEFT");
        assert_unnamed(&workshop, PACKAGES, "LEFT");
    }
}

#[test]
fn an_unknown_link_unticks_even_as_a_scope() {
    for write in TOOLS {
        for name in ["linked", "@linked"] {
            let workshop = Workshop::new();
            write(&workshop);
            workshop.write("library/index.js");
            let link = workshop.path(PACKAGES).join(name);
            link_to_folder(&workshop.path("library"), &link);
            assert_unnamed(&workshop, PACKAGES, name);
        }
    }
}

#[test]
fn an_empty_scope_and_what_tools_keep_there_change_nothing() {
    for write in TOOLS {
        let workshop = Workshop::new();
        write(&workshop);
        std::fs::create_dir_all(workshop.path(PACKAGES).join("@scope")).unwrap();
        for kept in [".bin/left", ".cache/loader/file", ".vite/deps/file.js"] {
            workshop.write(&format!("{PACKAGES}/{kept}"));
        }
        assert_ticked(&workshop, PACKAGES);
    }
}

#[test]
fn the_first_unknown_name_is_shown() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    for name in ["zebra", "hand", "@scope/hand", "other"] {
        workshop.write(&format!("{PACKAGES}/{name}/index.js"));
    }
    assert_unnamed(&workshop, PACKAGES, "@scope/hand");
}

#[test]
fn a_name_that_appeared_meanwhile_refuses_the_removal() {
    for write in TOOLS {
        let workshop = Workshop::new();
        write(&workshop);
        let found = workshop.scan();
        let item = found.get(&workshop, PACKAGES);
        assert!(item.preselected);
        workshop.write(&format!("{PACKAGES}/hand/index.js"));
        let refusal = workshop.ask_guard(item).unwrap_err();
        assert!(refusal.contains("it holds 'hand'"), "{refusal}");
    }
}

#[test]
fn a_record_that_names_less_meanwhile_refuses_the_removal() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    let found = workshop.scan();
    let item = found.get(&workshop, PACKAGES);
    let shorter = NPM.replace("packages/app/node_modules/left", "node_modules/moved");
    write_record(&workshop, ".package-lock.json", &shorter);
    let refusal = workshop.ask_guard(item).unwrap_err();
    assert!(refusal.contains("it holds 'left'"), "{refusal}");
}

#[test]
fn a_package_made_by_hand_before_the_last_installation_unticks_an_npm_project() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/package-lock.json");
    workshop.write("app/node_modules/left/node_modules/deep/index.js");
    workshop.write("app/node_modules/left/@inside/part/index.js");
    workshop.write("app/node_modules/@scope/right/index.js");
    let record = workshop.write_text("app/node_modules/.package-lock.json", NPM_PROJECT);
    set_age(&record, 20);
    assert_ticked(&workshop, "app/node_modules");
    workshop.write("app/node_modules/hand/index.js");
    assert_unnamed(&workshop, "app/node_modules", "hand");
}

#[test]
fn an_npm_record_that_cannot_be_used_names_nothing() {
    for record in [
        "content",
        r#"{"lockfileVersion": 3}"#,
        r#"{"lockfileVersion": 1, "packages": {"node_modules/left": {}}}"#,
        r#"{"lockfileVersion": 3, "packages": {"node_modules/left": {"extraneous": null}}}"#,
    ] {
        let workshop = Workshop::new();
        workshop.write("app/package.json");
        workshop.write("app/package-lock.json");
        workshop.write("app/node_modules/left/index.js");
        workshop.write_text("app/node_modules/.package-lock.json", record);
        assert_unnamed(&workshop, "app/node_modules", "left");
    }
}

#[test]
fn a_folder_in_place_of_a_link_of_npm_is_unknown() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    let member = workshop.path(TOP).join("app");
    link_to_folder(&workshop.path("mono/packages/app"), &member);
    assert_ticked(&workshop, TOP);
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    workshop.write(&format!("{TOP}/app/index.js"));
    assert_unnamed(&workshop, TOP, "app");
}

#[test]
fn only_npm_names_every_package_at_the_top() {
    for (record, lock_file) in [
        (".modules.yaml", "pnpm-lock.yaml"),
        (".yarn-state.yml", "yarn.lock"),
        (".yarn-integrity", "yarn.lock"),
    ] {
        let workshop = Workshop::new();
        workshop.write("app/package.json");
        workshop.write(&format!("app/{lock_file}"));
        workshop.write("app/node_modules/hoisted/index.js");
        workshop.write(&format!("app/node_modules/{record}"));
        assert_ticked(&workshop, "app/node_modules");
    }
}

#[test]
fn packages_that_pnpm_hoists_into_a_member_are_named_by_its_state() {
    let workshop = Workshop::new();
    write_pnpm_workspace(&workshop, PNPM);
    workshop.write(&format!("{PACKAGES}/deep/index.js"));
    assert_unnamed(&workshop, PACKAGES, "deep");
    let state = r#"{"hoistedLocations": {
        "deep@1.0.0": ["node_modules/deep", "packages/app/node_modules/deep"]
    }}"#;
    write_record(&workshop, ".modules.yaml", state);
    assert_ticked(&workshop, PACKAGES);
    write_record(
        &workshop,
        ".modules.yaml",
        &state.replace("s/deep\"]", "s/other\"]"),
    );
    assert_unnamed(&workshop, PACKAGES, "deep");
}
