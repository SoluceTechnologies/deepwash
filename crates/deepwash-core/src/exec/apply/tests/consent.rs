use std::collections::HashMap;
use std::time::{Duration, UNIX_EPOCH};

use super::fake_engine::{FakeEngine, describe_container_agreed_to};
use super::fixtures::{Applied, Workshop};
use crate::model::{ContainerConsent, LastRun, Size};
use crate::safety::LiveState;
use crate::safety::tests::fixtures::SHOWN_RUN;

const SHOWN_STOPPED: Option<ContainerConsent> = Some(ContainerConsent::OnlyStopped(SHOWN_RUN));
const SHOWN_RUNNING: Option<ContainerConsent> = Some(ContainerConsent::EvenRunning);

fn apply_to(consent: Option<ContainerConsent>, live: LiveState) -> (Applied, FakeEngine) {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_container_agreed_to("web", consent));
    let engine = FakeEngine {
        states: HashMap::from([("web".into(), live)]),
        ..FakeEngine::default()
    };
    (workshop.apply_with_engine(&engine), engine)
}

#[test]
fn running_container_is_never_forced_without_all() {
    for consent in [SHOWN_STOPPED, None] {
        let (applied, engine) = apply_to(consent, LiveState::Running);
        applied.explain_skip("web");
        assert!(engine.list_removals().is_empty(), "{consent:?}");
    }
}

#[test]
fn a_container_shown_as_running_and_agreed_to_goes_with_force() {
    let (applied, engine) = apply_to(SHOWN_RUNNING, LiveState::Running);
    assert_eq!(engine.list_removals(), ["running container web"]);
    assert_eq!(applied.report.removed, 1);
    assert_eq!(applied.report.freed, Size::Estimated(100));
}

#[test]
fn a_container_that_stopped_meanwhile_goes_without_force() {
    let (applied, engine) = apply_to(SHOWN_RUNNING, LiveState::Stopped(SHOWN_RUN));
    assert_eq!(engine.list_removals(), ["container web"]);
    assert_eq!(applied.report.removed, 1);
}

#[test]
fn a_container_that_ran_since_the_scan_stays_even_when_it_is_stopped_again() {
    let later = LastRun::Ended {
        started: Some(UNIX_EPOCH + Duration::from_secs(60)),
        finished: Some(UNIX_EPOCH + Duration::from_secs(90)),
    };
    let (applied, engine) = apply_to(SHOWN_STOPPED, LiveState::Stopped(later));
    assert!(applied.explain_skip("web").contains("ran again"));
    assert!(engine.list_removals().is_empty());
}

#[test]
fn a_container_that_is_gone_or_replaced_under_its_name_is_skipped() {
    let (applied, engine) = apply_to(SHOWN_STOPPED, LiveState::Gone);
    assert!(applied.explain_skip("web").contains("no longer exists"));
    assert!(engine.list_removals().is_empty());
}
