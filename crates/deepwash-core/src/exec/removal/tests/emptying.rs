use std::fs;
use std::path::Path;

use super::fixtures::{Project, exists};
use super::interference::replace_by_link;
#[cfg(unix)]
use super::permissions::permissions_do_not_apply_to_me;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::removal::{RemovalError, remove_path};
use crate::model::Method;
use crate::platform::metadata;
#[cfg(unix)]
use crate::safety::tests::fixtures::report_not_run;
use crate::safety::tests::fixtures::with_method;
use crate::safety::{Cleared, Refusal};

fn clear_for_emptying(project: &Project, folder: &Path) -> Cleared {
    let item = with_method(project.home.describe(folder), Method::EmptyContents);
    project.home.open_gate().check(&item).unwrap()
}

fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().next().is_none()
}

#[test]
fn emptied_folder_stays_and_keeps_its_identity() {
    let project = Project::new();
    let before = metadata(&project.target).unwrap().identity;
    remove_path(clear_for_emptying(&project, &project.target)).unwrap();
    assert_eq!(metadata(&project.target).unwrap().identity, before);
    assert!(is_empty(&project.target));
    project.assert_neighbours_are_intact();
}

#[test]
fn a_folder_that_is_empty_already_stays() {
    let project = Project::new();
    let folder = project.target.join("empty");
    remove_path(clear_for_emptying(&project, &folder)).unwrap();
    assert!(exists(&folder));
}

#[test]
fn a_folder_replaced_by_a_link_is_not_emptied() {
    let project = Project::new();
    let precious = project.home.create_file("precious/file");
    let cleared = clear_for_emptying(&project, &project.target);
    let target = project.target.clone();
    let elsewhere = project.home.path("precious");
    let mut change = Some(move || replace_by_link(&target, &elsewhere));
    let (outcome, _) = interfere(
        move |step| {
            if step == Step::OpeningItem
                && let Some(change) = change.take()
            {
                change();
            }
        },
        || remove_path(cleared),
    );
    assert!(
        matches!(
            outcome,
            Err(RemovalError::Refused(Refusal::Replaced { .. }))
        ),
        "{outcome:?}"
    );
    assert!(exists(&precious));
}

#[cfg(unix)]
#[test]
fn a_folder_without_write_permission_is_left_whole_and_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;

    if permissions_do_not_apply_to_me() {
        return report_not_run("the permissions of a folder do not stop root");
    }
    let project = Project::new();
    let cleared = clear_for_emptying(&project, &project.target);
    let set_mode = |mode| {
        fs::set_permissions(&project.target, fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o555);
    let outcome = remove_path(cleared);
    let mode = fs::metadata(&project.target).unwrap().permissions().mode() & 0o777;
    set_mode(0o755);
    assert!(
        matches!(outcome, Err(RemovalError::NotRemoved { .. })),
        "{outcome:?}"
    );
    assert_eq!(mode, 0o555);
    assert!(exists(&project.target.join("debug/deps/app.o")));
}

#[cfg(unix)]
#[test]
fn a_folder_is_emptied_when_the_one_that_holds_it_cannot_be_changed() {
    use std::os::unix::fs::PermissionsExt;

    if permissions_do_not_apply_to_me() {
        return report_not_run("the permissions of a folder do not stop root");
    }
    let project = Project::new();
    let cleared = clear_for_emptying(&project, &project.target);
    let parent = project.home.path("projects/app");
    let set_mode = |mode| fs::set_permissions(&parent, fs::Permissions::from_mode(mode)).unwrap();
    set_mode(0o555);
    let outcome = remove_path(cleared);
    set_mode(0o755);
    outcome.unwrap();
    assert!(is_empty(&project.target));
}
