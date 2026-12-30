use std::path::PathBuf;

use super::fixtures::{Workshop, collect, set_age};
use crate::model::Size;
use crate::sanitize::escape_text;

#[test]
fn recent_output_is_unticked() {
    let workshop = Workshop::new();
    for (project, age) in [("six", 6), ("eight", 8)] {
        workshop.write(&format!("{project}/Cargo.toml"));
        workshop.write(&format!("{project}/target/old"));
        set_age(
            &workshop.write(&format!("{project}/target/debug/deps/newest")),
            age,
        );
    }
    let found = workshop.scan();
    assert!(!found.is_ticked(&workshop, "six/target"));
    assert!(found.list_reasons(&workshop, "six/target")[0].contains("last 7 days"));
    assert!(found.is_ticked(&workshop, "eight/target"));
    let item = found.get(&workshop, "eight/target");
    assert!(item.last_used.is_some());
    assert!(item.size.known_bytes() > 0);
}

#[test]
fn a_new_folder_with_old_files_only_is_ticked() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/just-created/old");
    assert!(workshop.scan().is_ticked(&workshop, "app/target"));
}

#[test]
fn a_date_in_the_future_counts_as_recent() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    let file = workshop.write("app/target/output");
    let next_year = std::time::SystemTime::now() + std::time::Duration::from_secs(365 * 86_400);
    let file = std::fs::File::options().write(true).open(file).unwrap();
    file.set_modified(next_year).unwrap();
    assert!(!workshop.scan().is_ticked(&workshop, "app/target"));
}

#[test]
fn a_folder_without_files_has_no_age_and_is_unticked() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    std::fs::create_dir_all(workshop.path("app/target/debug")).unwrap();
    let found = workshop.scan();
    assert!(!found.is_ticked(&workshop, "app/target"));
    assert!(found.list_reasons(&workshop, "app/target")[0].contains("age"));
}

#[test]
fn a_repository_deep_inside_unticks_the_item() {
    let workshop = Workshop::new();
    workshop.write("app/Package.swift");
    workshop.write("app/.build/checkouts/library/file.swift");
    workshop.start_repository("app/.build/checkouts/library", "");
    let found = workshop.scan();
    assert!(found.is_offered(&workshop, "app/.build"));
    let reasons = found.list_reasons(&workshop, "app/.build");
    assert!(
        reasons
            .iter()
            .any(|reason| reason.contains("Git repository")),
        "{reasons:?}"
    );
    assert!(!found.is_ticked(&workshop, "app/.build"));
}

#[test]
fn a_mounted_folder_is_skipped_with_the_reason() {
    let workshop = Workshop::new();
    for project in ["on-it", "inside", "free"] {
        workshop.write(&format!("{project}/Cargo.toml"));
        workshop.write(&format!("{project}/target/deep/output"));
    }
    let mounted: Vec<PathBuf> = ["on-it/target", "inside/target/deep"]
        .map(|place| workshop.path(place))
        .into();
    let found = collect(&workshop.projects(&[workshop.path("")], &mounted));
    for place in ["on-it/target", "inside/target"] {
        let reason = found.explain_skip(&workshop, place);
        assert!(reason.contains("mounted"), "{reason}");
        assert_eq!(found.get(&workshop, place).size, Size::Unknown);
    }
    assert!(found.is_ticked(&workshop, "free/target"));
}

#[test]
fn a_mounted_folder_that_was_not_searched_is_named() {
    let workshop = Workshop::new();
    for project in ["disk/app", "asked/app", "free"] {
        workshop.write(&format!("{project}/Cargo.toml"));
        workshop.write(&format!("{project}/target/output"));
    }
    let mounted = ["disk", "asked"].map(|place| workshop.path(place));
    let roots = [workshop.path(""), workshop.path("asked")];
    let found = collect(&workshop.projects(&roots, &mounted));
    let [disk, asked] = mounted.map(|place| escape_text(place.as_os_str()));
    assert!(found.is_incomplete);
    assert_eq!(found.notes.len(), 1, "{:?}", found.notes);
    assert!(found.notes[0].contains(&disk), "{:?}", found.notes);
    assert!(found.notes[0].contains("deepwash purge"));
    assert!(!found.notes[0].contains(&asked));
    assert!(found.is_ticked(&workshop, "asked/app/target"));
}

#[cfg(unix)]
#[test]
fn a_mounted_folder_that_looks_like_a_link_is_named_too() {
    let workshop = Workshop::new();
    workshop.write("elsewhere/app/Cargo.toml");
    workshop.write("work/app/Cargo.toml");
    let volume = workshop.path("work/volume");
    std::os::unix::fs::symlink(workshop.path("elsewhere"), &volume).unwrap();
    std::os::unix::fs::symlink(workshop.path("elsewhere"), workshop.path("work/link")).unwrap();
    let found =
        collect(&workshop.projects(&[workshop.path("work")], std::slice::from_ref(&volume)));
    assert_eq!(found.notes.len(), 1, "{:?}", found.notes);
    assert!(found.notes[0].contains(&escape_text(volume.as_os_str())));
}

#[cfg(unix)]
#[test]
fn a_repository_mark_that_cannot_be_looked_up_counts_as_a_repository() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::safety::tests::fixtures::report_not_run;

    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/.git/HEAD");
    let target = workshop.path("app/target");
    set_permissions(&target, Permissions::from_mode(0o444)).unwrap();
    let is_administrator = std::fs::metadata(target.join(".git")).is_ok();
    let found = workshop.scan();
    set_permissions(&target, Permissions::from_mode(0o755)).unwrap();
    if is_administrator {
        return report_not_run("permissions do not apply to the administrator");
    }
    let reason = found.explain_skip(&workshop, "app/target");
    assert!(reason.contains("a Git repository of its own"), "{reason}");
}

#[cfg(unix)]
#[test]
fn a_partly_unreadable_item_is_unticked_and_a_closed_project_is_noted() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::model::Risk;
    use crate::safety::tests::fixtures::report_not_run;

    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    workshop.write("app/target/closed/output");
    workshop.write("closed/Cargo.toml");
    let closed = ["app/target/closed", "closed"].map(|place| workshop.path(place));
    for folder in &closed {
        set_permissions(folder, Permissions::from_mode(0o000)).unwrap();
    }
    let is_administrator = std::fs::read_dir(&closed[0]).is_ok();
    let found = workshop.scan();
    for folder in &closed {
        set_permissions(folder, Permissions::from_mode(0o755)).unwrap();
    }
    if is_administrator {
        return report_not_run("permissions do not apply to the administrator");
    }
    assert!(found.is_incomplete);
    assert!(!found.is_ticked(&workshop, "app/target"));
    let reasons = found.list_reasons(&workshop, "app/target");
    assert!(reasons[0].contains("could not be read"), "{reasons:?}");
    assert_eq!(found.get(&workshop, "app/target").risk, Risk::Data);
    assert!(
        found.notes[0].starts_with("1 folder could not be read"),
        "{:?}",
        found.notes
    );
    assert!(found.notes[0].contains("disappeared"), "{:?}", found.notes);
}
