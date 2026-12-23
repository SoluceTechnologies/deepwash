use super::fixtures::{Workshop, set_age};
use super::lock_files::{NPM, PNPM, YARN};

const NODE_WORKSPACE: &str = r#"{"name": "root", "workspaces": ["packages/*"]}"#;
fn write_workspace(workshop: &Workshop, lock_file: &str, lock: &str, record: &str) {
    workshop.write_text("mono/package.json", NODE_WORKSPACE);
    workshop.write_text(&format!("mono/{lock_file}"), lock);
    set_age(&workshop.write(&format!("mono/node_modules/{record}")), 20);
    workshop.write("mono/packages/app/package.json");
    workshop.write("mono/packages/app/node_modules/left/index.js");
}

fn write_npm_workspace(workshop: &Workshop) {
    write_workspace(workshop, "package-lock.json", NPM, ".package-lock.json");
}

fn write_pnpm_workspace(workshop: &Workshop) {
    write_workspace(workshop, "pnpm-lock.yaml", PNPM, ".modules.yaml");
}

fn assert_no_lock_file_covers(workshop: &Workshop, relative: &str) {
    let found = workshop.scan();
    assert!(!found.is_ticked(workshop, relative), "{relative} is ticked");
    let reasons = found.list_reasons(workshop, relative);
    assert!(reasons[0].contains("no lock file"), "{reasons:?}");
}

const PACKAGES: &str = "mono/packages/app/node_modules";

#[test]
fn the_packages_of_a_workspace_use_the_lock_and_the_record_at_its_top() {
    for (lock_file, lock, record) in [
        ("package-lock.json", NPM, ".package-lock.json"),
        ("npm-shrinkwrap.json", NPM, ".package-lock.json"),
        ("pnpm-lock.yaml", PNPM, ".modules.yaml"),
        ("yarn.lock", YARN, ".yarn-state.yml"),
    ] {
        let workshop = Workshop::new();
        write_workspace(&workshop, lock_file, lock, record);
        let found = workshop.scan();
        let reasons = found.list_reasons(&workshop, PACKAGES);
        assert!(
            found.is_ticked(&workshop, PACKAGES),
            "{record}: {reasons:?}"
        );
        workshop.ask_guard(found.get(&workshop, PACKAGES)).unwrap();
    }
}

#[test]
fn packages_that_are_only_links_have_the_age_of_their_installation() {
    let workshop = Workshop::new();
    write_pnpm_workspace(&workshop);
    std::fs::remove_dir_all(workshop.path(PACKAGES).join("left")).unwrap();
    assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    set_age(&workshop.path("mono/node_modules/.modules.yaml"), 2);
    assert!(!workshop.scan().is_ticked(&workshop, PACKAGES));
}

#[test]
fn a_package_changed_after_the_installation_of_the_workspace_is_unticked() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop);
    set_age(&workshop.path(PACKAGES).join("left/index.js"), 15);
    let found = workshop.scan();
    let reasons = found.list_reasons(&workshop, PACKAGES);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(reasons[0].contains("after the last install"), "{reasons:?}");
}

#[test]
fn a_package_outside_the_members_of_a_workspace_is_not_covered() {
    let handmade = "mono/fixtures/app/node_modules";
    for write in [write_npm_workspace, write_pnpm_workspace] {
        let workshop = Workshop::new();
        write(&workshop);
        workshop.write("mono/fixtures/app/package.json");
        workshop.write(&format!("{handmade}/handmade/index.js"));
        workshop.start_repository("mono", "node_modules\n");
        assert_no_lock_file_covers(&workshop, handmade);
        assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    }
}

#[test]
fn a_workspace_whose_lock_file_names_no_member_covers_nothing() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop);
    workshop.write_text("mono/package.json", r#"{"name": "root", "workspaces": []}"#);
    let lock = r#"{"lockfileVersion": 3, "packages": {"": {"name": "root", "workspaces": []}}}"#;
    workshop.write_text("mono/package-lock.json", lock);
    assert_no_lock_file_covers(&workshop, PACKAGES);

    let workshop = Workshop::new();
    write_pnpm_workspace(&workshop);
    workshop.write_text("mono/pnpm-workspace.yaml", "autoInstallPeers: true\n");
    let lock = "lockfileVersion: '9.0'\n\nimporters:\n\n  .: {}\n";
    workshop.write_text("mono/pnpm-lock.yaml", lock);
    assert_no_lock_file_covers(&workshop, PACKAGES);
}

#[test]
fn every_lock_file_beside_the_record_must_name_the_package() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop);
    workshop.write_text("mono/yarn.lock", YARN);
    assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    workshop.write_text("mono/yarn.lock", "# yarn lockfile v1\n");
    assert_no_lock_file_covers(&workshop, PACKAGES);
}

#[test]
fn a_nearer_lock_an_own_record_or_another_repository_hides_the_lock_above() {
    let prepare = |change: &dyn Fn(&Workshop)| {
        let workshop = Workshop::new();
        write_npm_workspace(&workshop);
        change(&workshop);
        assert_no_lock_file_covers(&workshop, PACKAGES);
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
fn a_lock_file_that_does_not_name_its_members_covers_nothing() {
    for (lock_file, lock, record) in [
        (
            "package-lock.json",
            "{\"lockfileVersion\": 1}",
            ".package-lock.json",
        ),
        ("yarn.lock", "# yarn lockfile v1\n", ".yarn-integrity"),
        ("bun.lock", "{\"lockfileVersion\": 1}", ".bun/file"),
    ] {
        let workshop = Workshop::new();
        write_workspace(&workshop, lock_file, lock, record);
        assert_no_lock_file_covers(&workshop, PACKAGES);
    }
}

#[test]
fn a_lock_file_that_cannot_be_used_covers_nothing() {
    let too_large = format!("{NPM}{}", " ".repeat(17 * 1024 * 1024));
    for lock in ["", "content", "{\"lockfileVersion\": 3}", &too_large] {
        let workshop = Workshop::new();
        write_npm_workspace(&workshop);
        workshop.write_text("mono/package-lock.json", lock);
        assert_no_lock_file_covers(&workshop, PACKAGES);
    }
}

#[cfg(unix)]
#[test]
fn a_lock_file_that_cannot_be_read_covers_nothing() {
    use std::os::unix::fs::PermissionsExt;
    if rustix::process::geteuid().is_root() {
        return crate::safety::tests::fixtures::report_not_run("root reads every file");
    }
    let workshop = Workshop::new();
    write_npm_workspace(&workshop);
    let lock = workshop.path("mono/package-lock.json");
    std::fs::set_permissions(lock, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert_no_lock_file_covers(&workshop, PACKAGES);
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
    workshop.write_text("mono/package-lock.json", NPM);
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
        assert_no_lock_file_covers(&workshop, &of_member);
    }
}

#[test]
fn a_former_member_that_npm_still_lists_is_not_covered() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop);
    let handmade = "mono/packages/old/node_modules";
    workshop.write("mono/packages/old/package.json");
    workshop.write(&format!("{handmade}/hand/index.js"));
    let found_with = |fields: &str| {
        let entries = format!("\"packages/old\": {fields},\n    \"packages/app\": {{");
        let lock = NPM.replace("\"packages/app\": {", &entries);
        workshop.write_text("mono/package-lock.json", &lock);
        workshop.scan()
    };
    let as_member = found_with("{}");
    assert!(as_member.is_ticked(&workshop, handmade));
    let as_former_member = found_with("{\"extraneous\": true}");
    assert!(as_former_member.is_ticked(&workshop, PACKAGES));
    assert_no_lock_file_covers(&workshop, handmade);
    let refusal = workshop.ask_guard(as_member.get(&workshop, handmade));
    assert!(refusal.unwrap_err().contains("no lock file"));
}

#[test]
fn the_guard_refuses_a_package_that_the_lock_file_no_longer_names() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop);
    let found = workshop.scan();
    workshop.write_text(
        "mono/package-lock.json",
        &NPM.replace("packages/app", "packages/other"),
    );
    let refusal = workshop.ask_guard(found.get(&workshop, PACKAGES));
    assert!(refusal.unwrap_err().contains("no lock file"));
}
