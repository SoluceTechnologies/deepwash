use crate::support::{MadeUpHome, NOTHING_REMOVED, Ran, create_file, is_there};

fn count_lines(ran: &Ran, line: &str) -> usize {
    ran.results.lines().filter(|found| *found == line).count()
}

#[test]
fn purge_without_apply_removes_nothing() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let ran = home.run(&["purge"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert_eq!(ran.results.lines().last(), Some(NOTHING_REMOVED));
    assert!(ran.results.contains("[x]"), "{}", ran.results);
    assert!(is_there(&target.join("debug").join("app")));
    assert!(!is_there(&home.locate_dirs().state));
}

#[test]
fn purge_apply_in_script_removes_preselected_only() {
    let home = MadeUpHome::new();
    let old = home.create_project("old");
    let recent = home.create_project_of("recent", 2, 100);
    let ran = home.run(&["purge", "--apply"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&old));
    assert!(is_there(&recent.join("debug").join("app")));
    for source in ["old", "recent"] {
        assert!(is_there(
            &home.locate(&["Projects", source, "src", "main.rs"])
        ));
    }
    assert!(ran.results.contains("changed in the last 7 days"));
    assert!(ran.results.contains("Removed 1 item"), "{}", ran.results);
    assert_eq!(count_lines(&ran, NOTHING_REMOVED), 0);
}

#[test]
fn dry_run_beats_apply() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    for arguments in [
        &["purge", "--dry-run", "--apply"][..],
        &["--apply", "--yes", "purge", "--dry-run"],
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 0, "{}", ran.messages);
        assert!(ran.results.contains("Nothing was removed"));
        assert!(is_there(&target.join("debug").join("app")));
    }
}

#[test]
fn yes_without_apply_is_usage_error() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let ran = home.run(&["purge", "--yes"]);
    assert_eq!(ran.code, 2);
    assert!(ran.messages.contains("--apply"));
    assert!(is_there(&target));
}

#[test]
fn missing_path_exits_2() {
    let home = MadeUpHome::new();
    let file = home.locate(&["file"]);
    create_file(&file, 1, 1);
    for path in [home.locate(&["missing"]), file, "".into()] {
        let arguments = ["purge".into(), path.into_os_string(), "--apply".into()];
        assert_eq!(home.run(&arguments).code, 2);
    }
}

#[test]
fn only_the_given_path_is_cleaned() {
    let home = MadeUpHome::new();
    let chosen = home.create_project("chosen");
    let other = home.create_project("other");
    let folder = chosen.parent().unwrap().as_os_str().to_os_string();
    let ran = home.run(&["purge".into(), folder, "--apply".into()]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&chosen));
    assert!(is_there(&other));
}

#[test]
fn an_added_name_is_offered_and_checked_again_before_the_removal() {
    let home = MadeUpHome::new();
    let added = home.create_project("app").with_file_name("out");
    create_file(&added.join("file"), 30, 10);
    assert!(!home.run(&["purge"]).results.contains("name you added"));
    let (_, document) = home.run_json(&["purge", "--name", "out"]);
    let mut items = document["items"].as_array().unwrap().iter();
    let id = items.find(|item| item["name"] == "out").unwrap()["id"].as_str();
    let ran = home.run(&["purge", "--name", "out", "--apply", "--select", id.unwrap()]);
    assert_eq!(ran.code, 0, "{}{}", ran.results, ran.messages);
    assert!(!is_there(&added));
    for unusable in ["", "..", "a/b"] {
        assert_eq!(home.run(&["purge", "--name", unusable]).code, 2);
    }
}

#[test]
fn a_home_without_any_project_has_nothing_to_remove() {
    let home = MadeUpHome::new();
    for arguments in [&["purge"][..], &["purge", "--apply"]] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 0, "{}", ran.messages);
        assert!(
            ran.results
                .contains("Nothing that can be removed was found")
        );
    }
}

#[test]
fn the_biggest_project_comes_first_and_sizes_and_ages_are_shown() {
    let home = MadeUpHome::new();
    home.create_project_of("a-small", 30, 1_000);
    home.create_project_of("b-big", 40, 3_000_000);
    let ran = home.run(&["purge"]);
    let position = |text: &str| ran.results.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(position("b-big") < position("a-small"), "{}", ran.results);
    position("30 days");
    position("40 days");
    position("3 MB");
    assert!(!ran.results.contains('\u{1b}'));
}

#[test]
fn the_folders_of_the_config_are_scanned_and_kept_folders_are_never_ticked() {
    let home = MadeUpHome::new();
    let elsewhere = home.create_project("app");
    let kept = home.locate(&["work", "kept"]);
    create_file(&kept.join("Cargo.toml"), 30, 1);
    create_file(&kept.join("target").join("file"), 30, 1);
    home.write_config("purge_paths = ['~/work']\nkeep = ['~/work/kept']\n");
    let preview = home.run(&["purge"]);
    assert!(preview.results.contains("keep list"), "{}", preview.results);
    assert!(!preview.results.contains("[x]  "), "{}", preview.results);
    assert_eq!(home.run(&["purge", "--apply"]).code, 0);
    assert!(is_there(&kept.join("target").join("file")));
    assert!(is_there(&elsewhere));
}

#[test]
fn a_list_without_a_ticked_item_does_not_ask_for_apply() {
    let home = MadeUpHome::new();
    let nothing_ticked = "Nothing was removed, because no item is selected.";
    let empty = home.run(&["purge", home.home.to_str().unwrap()]);
    assert_eq!(empty.results.lines().last(), Some(nothing_ticked));
    home.create_project_of("recent", 2, 100);
    let recent = home.run(&["purge"]);
    assert!(recent.results.contains("[ ]"), "{}", recent.results);
    assert_eq!(recent.results.lines().last(), Some(nothing_ticked));
}

#[test]
fn the_build_output_itself_as_path_gets_an_advice() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let advice = "give the folder of the project instead";
    let inside = home.run(&["purge", target.to_str().unwrap()]);
    assert_eq!(inside.code, 0);
    assert!(inside.results.contains(advice), "{}", inside.results);
    let project = home.run(&["purge", target.parent().unwrap().to_str().unwrap()]);
    assert!(!project.results.contains(advice), "{}", project.results);
}

#[test]
fn a_place_without_projects_is_named_and_gets_no_advice_about_build_output() {
    let home = MadeUpHome::new();
    for names in [&[".cache"][..], &[".local", "share", "Trash"]] {
        let place = home.locate(names);
        std::fs::create_dir_all(&place).unwrap();
        let ran = home.run(&["purge", place.to_str().unwrap()]);
        assert_eq!(ran.code, 0, "{ran:?}");
        let expected = "is a place where no projects are searched, so it was not scanned";
        assert!(ran.results.contains(expected), "{ran:?}");
        assert!(!ran.results.contains("build output itself"), "{ran:?}");
    }
}
