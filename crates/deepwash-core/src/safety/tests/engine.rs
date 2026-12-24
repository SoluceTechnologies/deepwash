use std::sync::Arc;

use super::fixtures::{SHOWN_RUN, TemporaryHome, describe_engine_object};
use super::guards::ObjectingGuard;
use super::sandbox::open_gate_inside;
use crate::model::{DockerKind, Item, State, Tool};
use crate::safety::{LiveState, Refusal};

#[test]
fn only_a_stopped_container_is_cleared() {
    let home = TemporaryHome::new();
    let gate = home.open_gate();
    let container = describe_engine_object(DockerKind::Container);
    let cleared = gate
        .check_engine(&container, &LiveState::Stopped(SHOWN_RUN))
        .unwrap();
    assert_eq!(cleared.target(), &container.target);
    assert!(matches!(
        gate.check_engine(&container, &LiveState::Running),
        Err(Refusal::Running { .. })
    ));
    assert!(matches!(
        gate.check_engine(&container, &LiveState::Gone),
        Err(Refusal::EngineObjectGone { .. })
    ));
    assert!(matches!(
        gate.check_engine(&container, &LiveState::NotApplicable),
        Err(Refusal::UnexpectedState { .. })
    ));
}

#[test]
fn other_objects_have_no_running_state() {
    let home = TemporaryHome::new();
    let gate = home.open_gate();
    for kind in [
        DockerKind::Image,
        DockerKind::Network,
        DockerKind::Volume,
        DockerKind::BuildCache,
    ] {
        let item = describe_engine_object(kind);
        assert!(gate.check_engine(&item, &LiveState::NotApplicable).is_ok());
        assert!(matches!(
            gate.check_engine(&item, &LiveState::Gone),
            Err(Refusal::EngineObjectGone { .. })
        ));
        for state in [LiveState::Stopped(SHOWN_RUN), LiveState::Running] {
            assert!(matches!(
                gate.check_engine(&item, &state),
                Err(Refusal::UnexpectedState { .. })
            ));
        }
    }
}

#[test]
fn a_container_that_is_not_available_is_refused() {
    let home = TemporaryHome::new();
    let container = Item {
        state: State::Protected("in use".into()),
        ..describe_engine_object(DockerKind::Container)
    };
    assert!(matches!(
        home.open_gate()
            .check_engine(&container, &LiveState::Stopped(SHOWN_RUN)),
        Err(Refusal::NotAvailable { .. })
    ));
}

#[test]
fn a_folder_is_not_checked_as_a_container_object() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    assert!(matches!(
        home.open_gate()
            .check_engine(&home.describe(&folder), &LiveState::NotApplicable),
        Err(Refusal::WrongTarget { .. })
    ));
}

#[test]
fn container_objects_are_outside_every_sandbox() {
    let home = TemporaryHome::new();
    let sandbox = home.create_folder("projects/sandbox");
    let gate = open_gate_inside(&home, sandbox.as_os_str());
    let image = describe_engine_object(DockerKind::Image);
    assert!(matches!(
        gate.check_engine(&image, &LiveState::NotApplicable),
        Err(Refusal::OutsideSandbox { .. })
    ));
}

#[test]
fn a_container_guard_is_asked_when_there_is_one() {
    let home = TemporaryHome::new();
    let image = describe_engine_object(DockerKind::Image);
    let gate = home.open_gate();
    assert!(gate.check_engine(&image, &LiveState::NotApplicable).is_ok());
    let gate = gate.with_guard(Tool::Docker, Arc::new(ObjectingGuard));
    assert!(matches!(
        gate.check_engine(&image, &LiveState::NotApplicable),
        Err(Refusal::Guard { .. })
    ));
}

#[test]
fn a_running_container_is_named_with_what_to_do() {
    let home = TemporaryHome::new();
    let container = describe_engine_object(DockerKind::Container);
    let refusal = home
        .open_gate()
        .check_engine(&container, &LiveState::Running)
        .unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "'label' is running. Stop it first, then scan again"
    );
}
