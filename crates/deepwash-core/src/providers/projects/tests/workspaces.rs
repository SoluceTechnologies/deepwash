use super::fixtures::{Workshop, set_age};

const NODE_WORKSPACE: &str = r#"{"name": "root", "workspaces": ["packages/*"]}"#;
const UV_WORKSPACE: &str =
    "[project]\nname = \"root\"\n[tool.uv.workspace]\nmembers = [\"packages/*\"]\n";

fn write_workspace(workshop: &Workshop, lock_file: &str, record: &str) {
    workshop.write_text("mono/package.json", NODE_WORKSPACE);
    workshop.write(&format!("mono/{lock_file}"));
    set_age(&workshop.write(&format!("mono/node_modules/{record}")), 20);
    workshop.write("mono/packages/app/package.json");
    workshop.write("mono/packages/app/node_modules/left/index.js");
}

const PACKAGES: &str = "mono/packages/app/node_modules";

#[test]
fn the_packages_of_a_workspace_use_the_lock_and_the_record_at_its_top() {
    for (lock_file, record) in [
        ("package-lock.json", ".package-lock.json"),
        ("yarn.lock", ".yarn-state.yml"),
        ("yarn.lock", ".yarn-integrity"),
    ] {
        let workshop = Workshop::new();
        write_workspace(&workshop, lock_file, record);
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
fn a_pnpm_workspace_is_declared_in_its_own_file() {
    let workshop = Workshop::new();
    write_workspace(&workshop, "pnpm-lock.yaml", ".modules.yaml");
    workshop.write("mono/package.json");
    assert!(!workshop.scan().is_ticked(&workshop, PACKAGES));
    workshop.write("mono/pnpm-workspace.yaml");
    assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
}

#[test]
fn packages_that_are_only_links_have_the_age_of_their_installation() {
    let workshop = Workshop::new();
    write_workspace(&workshop, "pnpm-lock.yaml", ".modules.yaml");
    workshop.write("mono/pnpm-workspace.yaml");
    std::fs::remove_dir_all(workshop.path(PACKAGES).join("left")).unwrap();
    assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
    set_age(&workshop.path("mono/node_modules/.modules.yaml"), 2);
    assert!(!workshop.scan().is_ticked(&workshop, PACKAGES));
}

#[test]
fn a_package_changed_after_the_installation_of_the_workspace_is_unticked() {
    let workshop = Workshop::new();
    write_workspace(&workshop, "package-lock.json", ".package-lock.json");
    set_age(&workshop.path(PACKAGES).join("left/index.js"), 15);
    let found = workshop.scan();
    let reasons = found.list_reasons(&workshop, PACKAGES);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(reasons[0].contains("after the last install"), "{reasons:?}");
}

#[test]
fn bun_workspaces_have_a_lock_but_no_record() {
    let workshop = Workshop::new();
    write_workspace(&workshop, "bun.lock", ".bun/file");
    let found = workshop.scan();
    let reasons = found.list_reasons(&workshop, PACKAGES);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(reasons[0].contains("no install record"), "{reasons:?}");
}

#[test]
fn a_lock_file_above_that_does_not_cover_the_package_does_not_count() {
    let prepare = |change: &dyn Fn(&Workshop)| {
        let workshop = Workshop::new();
        write_workspace(&workshop, "package-lock.json", ".package-lock.json");
        change(&workshop);
        let found = workshop.scan();
        let reasons = found.list_reasons(&workshop, PACKAGES);
        assert!(reasons[0].contains("no lock file"), "{reasons:?}");
    };
    prepare(&|workshop| {
        workshop.write_text("mono/package.json", r#"{"name": "root"}"#);
    });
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
fn an_environment_in_a_uv_workspace_uses_the_lock_at_its_top() {
    let workshop = Workshop::new();
    workshop.write_text("mono/pyproject.toml", UV_WORKSPACE);
    workshop.write("mono/uv.lock");
    workshop.write("mono/packages/app/pyproject.toml");
    workshop.write("mono/packages/app/.venv/pyvenv.cfg");
    workshop.write("mono/scripts/.venv/pyvenv.cfg");
    let found = workshop.scan();
    let member = "mono/packages/app/.venv";
    let reasons = found.list_reasons(&workshop, member);
    assert!(found.is_ticked(&workshop, member), "{reasons:?}");
    workshop.ask_guard(found.get(&workshop, member)).unwrap();
    assert!(!found.is_ticked(&workshop, "mono/scripts/.venv"));
    workshop.write_text("mono/pyproject.toml", "[project]\nname = \"root\"\n");
    assert!(!workshop.scan().is_ticked(&workshop, member));
}
