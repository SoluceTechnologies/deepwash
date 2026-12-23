use super::fixtures::{CACHE_TAG, Workshop};
use crate::model::Item;
use crate::safety::Guard;

fn write_tag(workshop: &Workshop, folder: &str) {
    workshop.write_text(&format!("{folder}/CACHEDIR.TAG"), CACHE_TAG);
}

fn write_project(workshop: &Workshop, folder: &str) {
    workshop.write(&format!("{folder}/Cargo.toml"));
    workshop.write(&format!("{folder}/src/main.rs"));
    workshop.write(&format!("{folder}/target/output"));
}

#[test]
fn a_tagged_folder_that_holds_a_project_is_searched_and_never_offered() {
    let workshop = Workshop::new();
    write_tag(&workshop, "group");
    write_project(&workshop, "group/deep/app");
    workshop.start_repository("group/deep/app", "target\n");
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    assert!(found.is_ticked(&workshop, "group/deep/app/target"));
}

#[test]
fn work_hidden_anywhere_in_a_tagged_folder_keeps_it() {
    for work in [
        ".hidden/deep/Cargo.toml",
        "node_modules/tool/package.json",
        "notes/.git/HEAD",
        "environment/lib/Pipfile",
    ] {
        let workshop = Workshop::new();
        write_tag(&workshop, "group");
        workshop.write("group/environment/pyvenv.cfg");
        workshop.write(&format!("group/{work}"));
        workshop.write("group/.hidden/deep/target/output");
        let found = workshop.scan();
        assert!(found.items.is_empty(), "{work}: {:?}", found.list_ids());
    }
}

#[test]
fn a_bare_repository_in_a_tagged_folder_keeps_it() {
    let workshop = Workshop::new();
    write_tag(&workshop, "group");
    std::fs::create_dir(workshop.path("group/saved.git")).unwrap();
    workshop.git("group/saved.git", &["init", "-q", "--bare", "--template="]);
    assert!(workshop.scan().items.is_empty());
}

#[test]
fn a_tagged_folder_without_any_project_is_one_item() {
    let workshop = Workshop::new();
    write_tag(&workshop, "cache");
    write_tag(&workshop, "cache/inner");
    workshop.write("cache/inner/data");
    workshop.write("cache/.venv/pyvenv.cfg");
    workshop.write("cache/.hidden/data");
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    assert!(found.is_offered(&workshop, "cache"));
}

#[test]
fn a_clean_cache_beside_a_project_is_offered_alone() {
    let workshop = Workshop::new();
    write_tag(&workshop, "group");
    write_tag(&workshop, "group/cache");
    workshop.write("group/cache/data");
    write_project(&workshop, "group/app");
    let found = workshop.scan();
    assert_eq!(found.items.len(), 2, "{:#?}", found.list_ids());
    assert!(found.is_offered(&workshop, "group/cache"));
    assert!(found.is_offered(&workshop, "group/app/target"));
}

#[test]
fn a_tagged_folder_around_the_home_or_a_scanned_folder_is_never_offered() {
    let workshop = Workshop::new();
    write_tag(&workshop, "outer");
    workshop.write("outer/inner/data");
    let found = workshop.scan_roots(&[workshop.path(""), workshop.path("outer/inner")]);
    assert!(found.items.is_empty(), "{:#?}", found.list_ids());

    let workshop = Workshop::new();
    write_tag(&workshop, "../../home");
    let above_the_home = workshop.home.parent().unwrap().to_path_buf();
    let found = workshop.scan_roots(&[above_the_home]);
    assert!(found.items.is_empty(), "{:#?}", found.list_ids());
}

#[test]
fn a_project_in_a_cache_inside_another_cache_keeps_both() {
    let workshop = Workshop::new();
    write_tag(&workshop, "outer");
    write_tag(&workshop, "outer/inner");
    write_project(&workshop, "outer/inner/app");
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    assert!(found.is_offered(&workshop, "outer/inner/app/target"));
}

#[test]
fn the_guard_refuses_a_tagged_folder_where_a_project_appeared() {
    for work in ["deep/app/Cargo.toml", "deep/.hidden/.git/HEAD"] {
        let workshop = Workshop::new();
        write_tag(&workshop, "cache");
        workshop.write("cache/deep/data");
        let item: Item = workshop.scan().get(&workshop, "cache").clone();
        workshop.ask_guard(&item).unwrap();
        workshop.write(&format!("cache/{work}"));
        let refusal = workshop.ask_guard(&item).unwrap_err();
        assert!(refusal.contains("project"), "{refusal}");
    }
}

#[test]
fn a_cancelled_guard_does_not_vouch_for_a_tagged_folder() {
    let workshop = Workshop::new();
    write_tag(&workshop, "cache");
    let item: Item = workshop.scan().get(&workshop, "cache").clone();
    let guard = workshop.guard();
    guard.cancel.cancel();
    assert!(guard.still_ok(&item).unwrap_err().contains("not read"));
}

#[cfg(unix)]
#[test]
fn the_guard_refuses_a_tagged_folder_that_it_cannot_read_entirely() {
    use std::fs::{Permissions, read_dir, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::safety::tests::fixtures::report_not_run;

    let workshop = Workshop::new();
    write_tag(&workshop, "cache");
    workshop.write("cache/closed/data");
    let item: Item = workshop.scan().get(&workshop, "cache").clone();
    let closed = workshop.path("cache/closed");
    set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let is_administrator = read_dir(&closed).is_ok();
    let refusal = workshop.ask_guard(&item);
    set_permissions(&closed, Permissions::from_mode(0o755)).unwrap();
    if is_administrator {
        return report_not_run("permissions do not apply to the administrator");
    }
    assert!(refusal.unwrap_err().contains("not read"));
}
