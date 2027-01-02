use super::fixtures::{Project, exists};
use crate::exec::removal::{RemovalError, remove_path};
use crate::model::{DockerKind, InUse};
use crate::safety::tests::fixtures::describe_engine_object;
use crate::safety::{LiveState, Refusal};

#[test]
fn a_container_object_is_not_removed_as_a_path() {
    let project = Project::new();
    let image = describe_engine_object(DockerKind::Image);
    let gate = project.home.open_gate();
    let cleared = gate
        .check_engine(&image, &LiveState::Listed(InUse::No))
        .unwrap();
    assert!(matches!(
        remove_path(cleared),
        Err(RemovalError::Refused(Refusal::WrongTarget { .. }))
    ));
}

#[test]
fn an_item_that_vanished_after_the_check_is_reported_as_gone() {
    let project = Project::new();
    let cleared = project.clear_target();
    std::fs::rename(&project.target, project.home.path("projects/app/moved")).unwrap();
    assert!(matches!(
        remove_path(cleared),
        Err(RemovalError::Refused(Refusal::Gone { .. }))
    ));
    assert!(exists(
        &project.home.path("projects/app/moved/debug/deps/app.o")
    ));
}
