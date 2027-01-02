use super::active_projects::{assert_only_active, change, create_rust_project};
use super::fixtures::{Found, Workshop, set_age, write_aged_file};
use crate::test_git::run_git;

fn write_parts_without_a_project_file_at_the_top() -> Workshop {
    let workshop = Workshop::new();
    for part in ["frontend", "backend"] {
        workshop.write(&format!("shop/{part}/Cargo.toml"));
        workshop.write(&format!("shop/{part}/target/output"));
    }
    workshop.write("shop/README.md");
    workshop.write("other/Cargo.toml");
    workshop.write("other/target/output");
    workshop.start_repository("shop", "target\n");
    workshop
}

fn list_ticked_parts(workshop: &Workshop, found: &Found) -> [bool; 2] {
    ["frontend", "backend"].map(|part| found.is_ticked(workshop, &format!("shop/{part}/target")))
}

#[test]
fn a_change_anywhere_in_a_repository_unticks_all_its_output() {
    for changed in [
        "shop/README.md",
        "shop/frontend/main.rs",
        "shop/notes/day.md",
    ] {
        let workshop = write_parts_without_a_project_file_at_the_top();
        assert_eq!(list_ticked_parts(&workshop, &workshop.scan()), [true; 2]);
        set_age(&workshop.write(changed), 1);
        let found = workshop.scan();
        assert_eq!(list_ticked_parts(&workshop, &found), [false; 2]);
        assert!(found.is_ticked(&workshop, "other/target"), "{changed}");
    }
}

#[test]
fn a_scan_inside_a_repository_counts_what_it_sees_there() {
    let workshop = write_parts_without_a_project_file_at_the_top();
    set_age(&workshop.write("shop/frontend/main.rs"), 1);
    let [frontend, backend] = ["shop/frontend", "shop/backend"].map(|part| workshop.path(part));
    let found = workshop.scan_roots(std::slice::from_ref(&backend));
    assert!(found.is_ticked(&workshop, "shop/backend/target"));
    let found = workshop.scan_roots(&[frontend, backend]);
    assert_eq!(list_ticked_parts(&workshop, &found), [false; 2]);
}

#[test]
fn a_change_at_the_top_of_a_scan_inside_a_repository_counts() {
    let workshop = Workshop::new();
    workshop.write("shop/services/backend/Cargo.toml");
    workshop.write("shop/services/backend/target/output");
    set_age(&workshop.write("shop/services/notes.md"), 1);
    workshop.start_repository("shop", "target\n");
    let found = workshop.scan_roots(&[workshop.path("shop/services")]);
    assert!(!found.is_ticked(&workshop, "shop/services/backend/target"));
}

#[test]
fn a_home_that_is_a_repository_or_a_project_is_no_project_for_what_is_below() {
    for is_repository in [true, false] {
        let workshop = Workshop::new();
        for project in ["edited", "quiet"] {
            workshop.write(&format!("{project}/Cargo.toml"));
            workshop.write(&format!("{project}/target/output"));
        }
        set_age(&workshop.write("edited/main.rs"), 1);
        write_aged_file(&workshop.path_in_home("notes.txt"), "text", 1);
        write_aged_file(&workshop.path_in_home("package.json"), "{}", 1);
        if is_repository {
            write_aged_file(&workshop.path_in_home(".gitignore"), "target\n", 30);
            run_git(&workshop.home, &["init", "-q", "--template="]);
            run_git(&workshop.home, &["add", ".gitignore"]);
        }
        let home = workshop.home.clone();
        let above = home.parent().unwrap().to_path_buf();
        for root in [workshop.path(""), home, above] {
            let found = workshop.scan_roots(std::slice::from_ref(&root));
            assert!(!found.is_ticked(&workshop, "edited/target"), "{root:?}");
            assert!(found.is_ticked(&workshop, "quiet/target"), "{root:?}");
        }
    }
}

#[test]
fn a_folder_above_the_home_is_no_project_for_what_is_beside_the_home() {
    let workshop = Workshop::new();
    let above = workshop.home.parent().unwrap().to_path_buf();
    write_aged_file(&above.join("package.json"), "{}", 1);
    write_aged_file(&above.join("beside").join("Cargo.toml"), "text", 30);
    let output = above.join("beside").join("target").join("output");
    write_aged_file(&output, "text", 30);
    let found = workshop.scan_roots(&[above]);
    assert_eq!(found.items.len(), 1);
    assert!(found.items[0].preselected, "{:?}", found.items[0]);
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
