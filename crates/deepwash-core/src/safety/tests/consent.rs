use std::time::UNIX_EPOCH;

use super::fixtures::{SHOWN_RUN, TemporaryHome, describe_engine_object};
use crate::model::{ContainerConsent, DockerKind, InUse, Item, LastRun, Target};
use crate::safety::{Cleared, LiveState, Refusal};

const RAN_LATER: LastRun = LastRun::Ended {
    started: None,
    finished: Some(UNIX_EPOCH),
};
const UNDATED: LastRun = LastRun::Ended {
    started: Some(UNIX_EPOCH),
    finished: None,
};
pub const EVERY_STATE: [LiveState; 13] = [
    LiveState::Stopped(SHOWN_RUN),
    LiveState::Stopped(RAN_LATER),
    LiveState::Stopped(UNDATED),
    LiveState::Stopped(LastRun::NeverStarted),
    LiveState::Running,
    LiveState::BeingRemoved,
    LiveState::Listed(InUse::No),
    LiveState::Listed(InUse::Unknown),
    LiveState::Listed(InUse::Yes),
    LiveState::Unclear,
    LiveState::NoLongerListed,
    LiveState::Gone,
    LiveState::NotApplicable,
];

fn agree_to(consent: Option<ContainerConsent>) -> Item {
    let mut item = describe_engine_object(DockerKind::Container);
    if let Target::Docker { consent: given, .. } = &mut item.target {
        *given = consent;
    }
    item
}

fn check(consent: Option<ContainerConsent>, live: LiveState) -> Result<Cleared, Refusal> {
    let home = TemporaryHome::new();
    home.open_gate().check_engine(&agree_to(consent), &live)
}

fn list_cleared_states(consent: Option<ContainerConsent>) -> Vec<LiveState> {
    let states = EVERY_STATE.into_iter();
    states
        .filter(|live| check(consent, *live).is_ok())
        .collect()
}

#[test]
fn a_container_shown_as_stopped_goes_only_when_it_did_not_run_since() {
    for shown in [SHOWN_RUN, LastRun::NeverStarted] {
        let consent = Some(ContainerConsent::OnlyStopped(shown));
        assert_eq!(list_cleared_states(consent), [LiveState::Stopped(shown)]);
    }
}

#[test]
fn a_container_shown_without_an_exit_date_never_goes() {
    let consent = Some(ContainerConsent::OnlyStopped(UNDATED));
    assert!(list_cleared_states(consent).is_empty());
    assert!(matches!(
        check(consent, LiveState::Stopped(UNDATED)),
        Err(Refusal::LastRunUnknown { .. })
    ));
}

#[test]
fn a_container_without_consent_never_goes() {
    assert!(list_cleared_states(None).is_empty());
}

#[test]
fn a_running_container_goes_only_with_the_consent_given_for_it() {
    let stopped_only = Some(ContainerConsent::OnlyStopped(SHOWN_RUN));
    assert!(matches!(
        check(stopped_only, LiveState::Running),
        Err(Refusal::Running { .. })
    ));
    let cleared = check(Some(ContainerConsent::EvenRunning), LiveState::Running).unwrap();
    assert_eq!(cleared.force_permit().unwrap().container(), "sha256:abc");
}

#[test]
fn only_a_container_that_runs_now_gets_a_permit_to_force() {
    for consent in [
        ContainerConsent::EvenRunning,
        ContainerConsent::OnlyStopped(SHOWN_RUN),
    ] {
        for live in list_cleared_states(Some(consent)) {
            let cleared = check(Some(consent), live).unwrap();
            let is_forced = cleared.force_permit().is_some();
            assert_eq!(is_forced, live == LiveState::Running, "{live:?}");
        }
    }
}

#[test]
fn a_consent_to_a_running_container_does_not_cover_an_unclear_state() {
    for live in [
        LiveState::BeingRemoved,
        LiveState::Listed(InUse::No),
        LiveState::Unclear,
        LiveState::NoLongerListed,
        LiveState::Gone,
        LiveState::NotApplicable,
    ] {
        let found = check(Some(ContainerConsent::EvenRunning), live);
        assert!(found.is_err(), "{live:?}");
    }
}

#[test]
fn each_reason_to_keep_a_container_is_named() {
    let consent = Some(ContainerConsent::OnlyStopped(SHOWN_RUN));
    assert!(matches!(
        check(consent, LiveState::Stopped(RAN_LATER)),
        Err(Refusal::RanSinceTheScan { .. })
    ));
    assert!(matches!(
        check(consent, LiveState::Stopped(UNDATED)),
        Err(Refusal::LastRunUnknown { .. })
    ));
    assert!(matches!(
        check(consent, LiveState::BeingRemoved),
        Err(Refusal::BeingRemoved { .. })
    ));
    assert!(matches!(
        check(consent, LiveState::Unclear),
        Err(Refusal::UnexpectedState { .. })
    ));
}
