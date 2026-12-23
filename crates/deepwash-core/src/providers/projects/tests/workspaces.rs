use super::fixtures::{Workshop, set_age};
use super::records::{NPM, PNPM};

const PACKAGES: &str = "mono/packages/app/node_modules";
const LEFT_OUT: &str = "mono/packages/other/node_modules";
const NPM_LOCK: &str = r#"{"lockfileVersion": 3, "packages": {
    "": {"workspaces": ["packages/*"]}, "packages/app": {}, "packages/other": {}
}}"#;
const PNPM_LOCK: &str = "lockfileVersion: '9.0'

importers:

  .: {}

  packages/app:
    dependencies: {}

  packages/other:
    dependencies: {}
";

fn write_workspace(workshop: &Workshop) {
    workshop.write_text("mono/package.json", r#"{"workspaces": ["packages/*"]}"#);
    for package in ["app", "other"] {
        workshop.write(&format!("mono/packages/{package}/package.json"));
        workshop.write(&format!(
            "mono/packages/{package}/node_modules/left/index.js"
        ));
    }
}

fn write_npm_workspace(workshop: &Workshop, record: &str) {
    write_workspace(workshop);
    workshop.write_text("mono/package-lock.json", NPM_LOCK);
    write_record(workshop, ".package-lock.json", record);
}

fn write_pnpm_workspace(workshop: &Workshop, record: &str) {
    write_workspace(workshop);
    workshop.write_text("mono/pnpm-lock.yaml", PNPM_LOCK);
    write_record(workshop, ".modules.yaml", "{}");
    write_record(workshop, ".pnpm/lock.yaml", record);
}

fn write_record(workshop: &Workshop, name: &str, text: &str) {
    let record = workshop.write_text(&format!("mono/node_modules/{name}"), text);
    set_age(&record, 20);
}

fn name_both(record: &str) -> String {
    let both = record.replacen(
        "\n  packages/app:",
        "\n  packages/other:\n    dependencies: {}\n\n  packages/app:",
        1,
    );
    both.replacen(
        "\"packages/app\": {",
        "\"packages/other\": {},\n    \"packages/app\": {",
        1,
    )
}

fn assert_no_record_covers(workshop: &Workshop, relative: &str) {
    let found = workshop.scan();
    assert!(!found.is_ticked(workshop, relative), "{relative} is ticked");
    let reasons = found.list_reasons(workshop, relative);
    assert!(reasons[0].contains("no lock file"), "{reasons:?}");
}

type WorkspaceWriter = fn(&Workshop, &str);

const TOOLS: [(WorkspaceWriter, &str); 2] =
    [(write_npm_workspace, NPM), (write_pnpm_workspace, PNPM)];

#[test]
fn every_member_of_a_full_installation_is_ticked() {
    for (write, record) in TOOLS {
        let workshop = Workshop::new();
        write(&workshop, &name_both(record));
        let found = workshop.scan();
        for package in [PACKAGES, LEFT_OUT] {
            let reasons = found.list_reasons(&workshop, package);
            assert!(
                found.is_ticked(&workshop, package),
                "{package}: {reasons:?}"
            );
            workshop.ask_guard(found.get(&workshop, package)).unwrap();
        }
    }
}

#[test]
fn a_package_left_out_of_a_partial_installation_stays_unticked_and_is_refused() {
    for (write, record) in TOOLS {
        let workshop = Workshop::new();
        write(&workshop, &name_both(record));
        let after_a_full_installation = workshop.scan();
        write(&workshop, record);
        assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
        assert_no_record_covers(&workshop, LEFT_OUT);
        let ticked = after_a_full_installation.get(&workshop, LEFT_OUT);
        assert!(ticked.preselected);
        let refusal = workshop.ask_guard(ticked);
        assert!(refusal.unwrap_err().contains("no lock file"));
    }
}

#[test]
fn a_package_that_holds_what_npm_did_not_install_is_not_covered() {
    let workshop = Workshop::new();
    let entry = r#""packages/other/node_modules/hand": {"extraneous": true},
    "packages/app": {"#;
    let record = name_both(NPM).replacen("\"packages/app\": {", entry, 1);
    write_npm_workspace(&workshop, &record);
    assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    assert_no_record_covers(&workshop, LEFT_OUT);
}

#[test]
fn a_member_in_which_pnpm_installed_nothing_is_not_covered() {
    let workshop = Workshop::new();
    let record = PNPM.replace("  .: {}\n", "  .: {}\n\n  packages/other: {}\n");
    write_pnpm_workspace(&workshop, &record);
    assert_no_record_covers(&workshop, LEFT_OUT);
}

#[test]
fn a_lock_file_must_still_be_at_the_top() {
    for (write, record) in TOOLS {
        let workshop = Workshop::new();
        write(&workshop, record);
        for lock_file in ["package-lock.json", "pnpm-lock.yaml"] {
            let _ = std::fs::remove_file(workshop.path("mono").join(lock_file));
        }
        assert_no_record_covers(&workshop, PACKAGES);
    }
}

#[test]
fn every_record_at_the_top_must_name_the_package() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    write_pnpm_workspace(&workshop, PNPM);
    assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    write_record(&workshop, ".yarn-integrity", "content");
    assert_no_record_covers(&workshop, PACKAGES);
}

#[test]
fn records_that_do_not_tell_what_was_installed_cover_nothing() {
    for (lock_file, record) in [
        ("yarn.lock", Some(".yarn-state.yml")),
        ("yarn.lock", Some(".yarn-integrity")),
        ("bun.lock", None),
        ("pnpm-lock.yaml", Some(".modules.yaml")),
    ] {
        let workshop = Workshop::new();
        write_workspace(&workshop);
        workshop.write(&format!("mono/{lock_file}"));
        if let Some(record) = record {
            write_record(&workshop, record, "packages/app");
        }
        assert_no_record_covers(&workshop, PACKAGES);
    }
}

#[test]
fn packages_that_are_only_links_have_the_age_of_their_installation() {
    let workshop = Workshop::new();
    write_pnpm_workspace(&workshop, PNPM);
    std::fs::remove_dir_all(workshop.path(PACKAGES).join("left")).unwrap();
    assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    set_age(&workshop.path("mono/node_modules/.modules.yaml"), 2);
    assert!(!workshop.scan().is_ticked(&workshop, PACKAGES));
}

#[test]
fn a_package_changed_after_the_installation_of_the_workspace_is_unticked() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    set_age(&workshop.path(PACKAGES).join("left/index.js"), 15);
    let found = workshop.scan();
    let reasons = found.list_reasons(&workshop, PACKAGES);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(reasons[0].contains("after the last install"), "{reasons:?}");
}

#[test]
fn a_package_that_no_installation_named_is_not_covered() {
    let handmade = "mono/fixtures/app/node_modules";
    for (write, record) in TOOLS {
        let workshop = Workshop::new();
        write(&workshop, record);
        workshop.write("mono/fixtures/app/package.json");
        workshop.write(&format!("{handmade}/handmade/index.js"));
        workshop.start_repository("mono", "node_modules\n");
        assert_no_record_covers(&workshop, handmade);
        assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    }
}

#[test]
fn a_nearer_lock_an_own_record_or_another_repository_hides_the_lock_above() {
    let prepare = |change: &dyn Fn(&Workshop)| {
        let workshop = Workshop::new();
        write_npm_workspace(&workshop, NPM);
        change(&workshop);
        assert_no_record_covers(&workshop, PACKAGES);
    };
    prepare(&|workshop| {
        workshop.write(&format!("{PACKAGES}/.package-lock.json"));
    });
    prepare(&|workshop| {
        workshop.write("mono/packages/yarn.lock");
    });
    prepare(&|workshop| {
        workshop.start_repository("mono/packages", "node_modules\n");
    });
}

#[test]
fn a_record_that_cannot_be_used_covers_nothing() {
    let too_large = format!("{NPM}{}", " ".repeat(17 * 1024 * 1024));
    for record in ["", "content", "{\"lockfileVersion\": 3}", &too_large] {
        let workshop = Workshop::new();
        write_npm_workspace(&workshop, record);
        assert_no_record_covers(&workshop, PACKAGES);
    }
}

#[cfg(unix)]
#[test]
fn a_record_that_cannot_be_read_covers_nothing() {
    use std::os::unix::fs::PermissionsExt;
    if rustix::process::geteuid().is_root() {
        return crate::safety::tests::fixtures::report_not_run("root reads every file");
    }
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    let record = workshop.path("mono/node_modules/.package-lock.json");
    std::fs::set_permissions(record, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert_no_record_covers(&workshop, PACKAGES);
}

#[test]
fn the_environment_of_a_member_needs_a_lock_file_beside_it() {
    let workshop = Workshop::new();
    let lock = "version = 1

[manifest]
members = [\"app\", \"root\"]

[[package]]
name = \"app\"
version = \"1\"
source = { virtual = \"packages/app\" }
";
    workshop.write_text("mono/uv.lock", lock);
    workshop.write_text("mono/package-lock.json", NPM_LOCK);
    write_record(&workshop, ".package-lock.json", NPM);
    for project in ["mono", "mono/packages/app"] {
        workshop.write(&format!("{project}/pyproject.toml"));
        workshop.write(&format!("{project}/.venv/pyvenv.cfg"));
        workshop.write(&format!("{project}/.tox/py/output"));
        workshop.write(&format!("{project}/.nox/tests/output"));
    }
    let found = workshop.scan();
    for environment in [".venv", ".tox", ".nox"] {
        assert!(found.is_ticked(&workshop, &format!("mono/{environment}")));
        let of_member = format!("mono/packages/app/{environment}");
        assert!(found.is_offered(&workshop, &of_member));
        assert_no_record_covers(&workshop, &of_member);
    }
}
