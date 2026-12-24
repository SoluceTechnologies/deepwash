use std::sync::Arc;

use super::consent::EVERY_STATE;
use super::fixtures::{SHOWN_RUN, TemporaryHome, describe_engine_object};
use super::guards::ObjectingGuard;
use super::sandbox::open_gate_inside;
use crate::model::{DockerKind, InUse, Item, State, Target, Tool};
use crate::safety::{Cleared, LiveState, Refusal};

const NOT_IN_USE: LiveState = LiveState::Listed(InUse::No);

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
    for (kind, usual) in [
        (DockerKind::Image, NOT_IN_USE),
        (DockerKind::Network, NOT_IN_USE),
        (DockerKind::Volume, NOT_IN_USE),
        (DockerKind::BuildCache, LiveState::NotApplicable),
    ] {
        let item = describe_engine_object(kind);
        let accepted = EVERY_STATE
            .into_iter()
            .filter(|live| gate.check_engine(&item, live).is_ok());
        assert_eq!(accepted.collect::<Vec<_>>(), [usual], "{kind:?}");
    }
}

fn check_use(shown: InUse, current: InUse) -> Result<Cleared, Refusal> {
    let home = TemporaryHome::new();
    let mut item = describe_engine_object(DockerKind::Volume);
    if let Target::Docker { used_elsewhere, .. } = &mut item.target {
        *used_elsewhere = shown;
    }
    home.open_gate()
        .check_engine(&item, &LiveState::Listed(current))
}

#[test]
fn an_object_in_use_never_goes() {
    for shown in [InUse::No, InUse::Unknown, InUse::Yes] {
        let found = check_use(shown, InUse::Yes);
        assert!(matches!(found, Err(Refusal::InUse { .. })), "{shown:?}");
    }
}

#[test]
fn a_doubt_that_was_not_shown_keeps_the_object() {
    assert!(matches!(
        check_use(InUse::No, InUse::Unknown),
        Err(Refusal::UseUnclear { .. })
    ));
    for shown in [InUse::Unknown, InUse::Yes] {
        assert!(check_use(shown, InUse::Unknown).is_ok(), "{shown:?}");
        assert!(check_use(shown, InUse::No).is_ok(), "{shown:?}");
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
        gate.check_engine(&image, &NOT_IN_USE),
        Err(Refusal::OutsideSandbox { .. })
    ));
}

#[test]
fn a_container_guard_is_asked_when_there_is_one() {
    let home = TemporaryHome::new();
    let image = describe_engine_object(DockerKind::Image);
    let gate = home.open_gate();
    assert!(gate.check_engine(&image, &NOT_IN_USE).is_ok());
    let gate = gate.with_guard(Tool::Docker, Arc::new(ObjectingGuard));
    assert!(matches!(
        gate.check_engine(&image, &NOT_IN_USE),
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
