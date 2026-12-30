use std::fs::File;
use std::time::{Duration, SystemTime};

use super::fixtures::{CACHE_TAG, Found, Workshop, collect, set_age};
use crate::sanitize::escape_text;

const ACTIVE: &str = "its project changed in the last 7 days";

fn create_rust_project(workshop: &Workshop, place: &str) {
    workshop.write(&format!("{place}/Cargo.toml"));
    workshop.write(&format!("{place}/src/deep/inside/main.rs"));
    workshop.write(&format!("{place}/target/debug/app"));
}

fn change(workshop: &Workshop, place: &str) {
    set_age(&workshop.write(place), 1);
}

fn write_file_of_next_year(workshop: &Workshop, place: &str) {
    let next_year = SystemTime::now() + Duration::from_secs(365 * 86_400);
    let file = File::options().write(true).open(workshop.write(place));
    file.unwrap().set_modified(next_year).unwrap();
}

fn assert_only_active(workshop: &Workshop, found: &Found, place: &str) {
    assert!(found.is_offered(workshop, place), "{place}");
    assert!(!found.is_ticked(workshop, place), "{place}");
    let reasons = found.list_reasons(workshop, place);
    assert_eq!(reasons.len(), 1, "{place}: {reasons:?}");
    let (start, end) = ("its project", "changed in the last 7 days");
    assert!(
        reasons[0].starts_with(start) && reasons[0].ends_with(end),
        "{place}: {reasons:?}"
    );
}

#[test]
fn old_output_of_a_project_that_changed_lately_is_unticked() {
    let workshop = Workshop::new();
    for project in ["edited", "quiet", "saved"] {
        create_rust_project(&workshop, project);
    }
    change(&workshop, "edited/src/deep/inside/main.rs");
    change(&workshop, "saved/src/deep/inside/main.rs");
    workshop.start_repository("saved", "target\n");
    let found = workshop.scan();
    assert_only_active(&workshop, &found, "edited/target");
    assert_only_active(&workshop, &found, "saved/target");
    assert!(found.is_ticked(&workshop, "quiet/target"));
    let shown = found.get(&workshop, "edited/target").last_used.unwrap();
    let age = SystemTime::now().duration_since(shown).unwrap();
    assert!(age > Duration::from_secs(29 * 86_400), "{age:?}");
}

#[test]
fn the_changed_project_is_named_when_it_is_not_the_one_shown() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "shop/backend");
    create_rust_project(&workshop, "alone");
    change(&workshop, "shop/frontend/index.js");
    change(&workshop, "alone/src/main.rs");
    workshop.start_repository("shop", "target\n");
    let found = workshop.scan();
    let shop = escape_text(workshop.path("shop").as_os_str());
    assert_eq!(
        found.list_reasons(&workshop, "shop/backend/target"),
        [format!("its project '{shop}' changed in the last 7 days")]
    );
    assert_eq!(found.list_reasons(&workshop, "alone/target"), [ACTIVE]);
}

#[test]
fn a_change_anywhere_in_the_outermost_project_unticks_all_its_output() {
    for changed in ["all", "all/edited", "all/edited/inner"] {
        let workshop = Workshop::new();
        let places = ["all", "all/edited", "all/edited/inner", "all/quiet"];
        for place in places.iter().chain(&["other"]) {
            create_rust_project(&workshop, place);
        }
        change(&workshop, &format!("{changed}/src/deep/inside/main.rs"));
        let found = workshop.scan();
        for place in places {
            assert_only_active(&workshop, &found, &format!("{place}/target"));
        }
        assert!(found.is_ticked(&workshop, "other/target"));
    }
}

#[test]
fn a_part_with_a_project_file_of_its_own_belongs_to_the_whole() {
    let workshop = Workshop::new();
    workshop.write("desktop/package.json");
    workshop.write("desktop/src-tauri/Cargo.toml");
    workshop.write("desktop/src-tauri/target/app");
    change(&workshop, "desktop/src/App.tsx");
    workshop.write("phone/package.json");
    workshop.write("phone/android/build.gradle");
    workshop.write("phone/android/app/build.gradle");
    workshop.write("phone/android/app/build/output");
    change(&workshop, "phone/App.tsx");
    workshop.write("tool/pyproject.toml");
    workshop.write("tool/tests/requirements.txt");
    workshop.write("tool/tests/__pycache__/module.pyc");
    change(&workshop, "tool/src/main.py");
    for project in ["desktop", "phone", "tool"] {
        workshop.start_repository(project, "target\nbuild\n__pycache__\n");
    }
    let found = workshop.scan();
    for place in [
        "desktop/src-tauri/target",
        "phone/android/app/build",
        "tool/tests/__pycache__",
    ] {
        assert_only_active(&workshop, &found, place);
    }
}

#[test]
fn a_repository_inside_a_project_is_a_project_of_its_own() {
    for (changed, quiet) in [("app", "app/library"), ("app/library", "app")] {
        let workshop = Workshop::new();
        for place in ["app", "app/library"] {
            create_rust_project(&workshop, place);
            workshop.start_repository(place, "target\n");
        }
        change(&workshop, &format!("{changed}/src/deep/inside/main.rs"));
        let found = workshop.scan();
        assert_only_active(&workshop, &found, &format!("{changed}/target"));
        assert!(found.is_ticked(&workshop, &format!("{quiet}/target")));
    }
}

#[test]
fn files_beside_the_worktrees_of_an_agent_are_no_change_of_the_project() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    for agent in [".claude", ".codex", ".grok"] {
        change(&workshop, &format!("app/{agent}/settings.json"));
    }
    assert!(workshop.scan().is_ticked(&workshop, "app/target"));
}

#[test]
fn what_tools_write_by_themselves_is_no_change_of_the_project() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    workshop.write("app/package.json");
    workshop.write("app/yarn.lock");
    for written_by_a_tool in [
        "app/node_modules/package/index.js",
        "app/src/node_modules/package/index.js",
        "app/.DS_Store",
        "app/.idea/workspace.xml",
        "app/src/Thumbs.db",
        "app/tsconfig.tsbuildinfo",
        "app/logs/server.log",
        "app/env/pyvenv.cfg",
        "app/env/lib/module.py",
        "app/downloads/CACHEDIR.TAG",
        "app/downloads/deep/data",
    ] {
        change(&workshop, written_by_a_tool);
    }
    set_age(
        &workshop.write_text("app/downloads/CACHEDIR.TAG", CACHE_TAG),
        1,
    );
    let found = workshop.scan();
    let reasons = found.list_reasons(&workshop, "app/target");
    assert!(found.is_ticked(&workshop, "app/target"), "{reasons:?}");
    assert!(!found.is_ticked(&workshop, "app/node_modules"));
    change(&workshop, "app/src/deep/inside/main.rs");
    assert_only_active(&workshop, &workshop.scan(), "app/target");
}

#[test]
fn a_project_inside_a_tagged_folder_is_looked_at_too() {
    let workshop = Workshop::new();
    workshop.write_text("tagged/CACHEDIR.TAG", CACHE_TAG);
    create_rust_project(&workshop, "tagged/app");
    change(&workshop, "tagged/app/src/deep/inside/main.rs");
    assert_only_active(&workshop, &workshop.scan(), "tagged/app/target");
}

#[test]
fn an_environment_with_only_a_lock_file_beside_it_has_a_project_too() {
    let workshop = Workshop::new();
    workshop.write("scripts/pylock.toml");
    workshop.write("scripts/.venv/pyvenv.cfg");
    workshop.write("scripts/tool.py");
    assert!(workshop.scan().is_ticked(&workshop, "scripts/.venv"));
    change(&workshop, "scripts/tool.py");
    assert_only_active(&workshop, &workshop.scan(), "scripts/.venv");
}

#[test]
fn a_project_file_dated_in_the_future_counts_as_a_change() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    write_file_of_next_year(&workshop, "app/src/clock.rs");
    assert_only_active(&workshop, &workshop.scan(), "app/target");
}

#[test]
fn a_change_that_is_found_last_still_counts() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    change(&workshop, &format!("app/{}main.rs", "d/".repeat(60)));
    for _ in 0..10 {
        assert_only_active(&workshop, &workshop.scan(), "app/target");
    }
}

#[test]
fn zero_recent_days_turn_the_question_off() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    change(&workshop, "app/src/deep/inside/main.rs");
    write_file_of_next_year(&workshop, "app/src/clock.rs");
    let mut projects = workshop.projects(&[workshop.path("")], &[]);
    projects.config.recent_days = 0;
    assert!(collect(&projects).is_ticked(&workshop, "app/target"));
}

#[test]
fn the_guard_does_not_ask_again_whether_the_project_changed() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    let found = workshop.scan();
    let ticked_by_the_scan = found.get(&workshop, "app/target");
    assert!(ticked_by_the_scan.preselected);
    change(&workshop, "app/src/deep/inside/main.rs");
    workshop.ask_guard(ticked_by_the_scan).unwrap();
    let found = workshop.scan();
    let ticked_by_hand = found.get(&workshop, "app/target");
    assert!(!ticked_by_hand.preselected);
    workshop.ask_guard(ticked_by_hand).unwrap();
}

#[cfg(unix)]
#[test]
fn a_project_with_a_folder_that_cannot_be_read_is_unticked() {
    use std::fs::{Permissions, read_dir, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::safety::tests::fixtures::report_not_run;

    let workshop = Workshop::new();
    let closed = ["closed", "without-details"];
    for project in closed.iter().chain(&["open"]) {
        create_rust_project(&workshop, project);
        workshop.write(&format!("{project}/private/file"));
    }
    let private = closed.map(|project| workshop.path(&format!("{project}/private")));
    let lists_names_only = if cfg!(target_os = "macos") {
        0o000
    } else {
        0o444
    };
    for (folder, mode) in private.iter().zip([0o000, lists_names_only]) {
        set_permissions(folder, Permissions::from_mode(mode)).unwrap();
    }
    let is_denied = read_dir(&private[0]).is_err();
    let found = workshop.scan();
    for folder in &private {
        set_permissions(folder, Permissions::from_mode(0o755)).unwrap();
    }
    if !is_denied {
        return report_not_run("permissions do not apply to the administrator");
    }
    for project in closed {
        let target = format!("{project}/target");
        assert!(!found.is_ticked(&workshop, &target), "{target}");
        let reasons = found.list_reasons(&workshop, &target);
        assert_eq!(reasons.len(), 1, "{reasons:?}");
        let expected = "a part of its project could not be read";
        assert!(reasons[0].contains(expected), "{reasons:?}");
    }
    assert!(found.is_ticked(&workshop, "open/target"));
}
