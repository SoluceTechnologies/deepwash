use super::fixtures::*;
use crate::model::{ContainerConsent, LastRun, Target};
use crate::providers::docker::plan::{DockerOpts, build};
use crate::providers::docker::{ContainerInfo, ContainerState, Snapshot};

const ID: &str = "container:one@default";

fn read_consent(container: ContainerInfo, options: &DockerOpts) -> Option<ContainerConsent> {
    let snapshot = Snapshot {
        containers: vec![container],
        ..describe_engine()
    };
    match &find(&build(&snapshot, options), ID).target {
        Target::Docker { consent, .. } => *consent,
        Target::Path { .. } | Target::Owner { .. } | Target::Report { .. } => None,
    }
}

#[test]
fn without_all_no_state_gives_a_consent_to_a_running_container() {
    for state in EVERY_STATE {
        let consent = read_consent(describe_container("one", state), &DEFAULTS);
        assert!(
            matches!(consent, Some(ContainerConsent::OnlyStopped(_))),
            "{state:?}"
        );
    }
}

#[test]
fn all_gives_it_only_to_what_is_shown_as_running() {
    for state in EVERY_STATE {
        let consent = read_consent(describe_container("one", state), &EVERYTHING);
        let is_shown_running = matches!(
            state,
            ContainerState::Running | ContainerState::Paused | ContainerState::Restarting
        );
        assert_eq!(
            consent == Some(ContainerConsent::EvenRunning),
            is_shown_running,
            "{state:?}"
        );
    }
}

#[test]
fn a_stopped_container_carries_the_dates_that_were_shown() {
    let container = describe_container("one", ContainerState::Exited);
    let shown = LastRun::Ended {
        started: days_ago(31),
        finished: days_ago(30),
    };
    let expected = Some(ContainerConsent::OnlyStopped(shown));
    assert_eq!(read_consent(container, &DEFAULTS), expected);
    let container = describe_container("one", ContainerState::Created);
    let expected = Some(ContainerConsent::OnlyStopped(LastRun::NeverStarted));
    assert_eq!(read_consent(container, &DEFAULTS), expected);
}

#[test]
fn only_containers_carry_a_consent() {
    let snapshot = Snapshot {
        images: vec![describe_dangling_image("sha256:old")],
        volumes: vec![describe_volume("data")],
        networks: vec![describe_network("shop")],
        cache: Some(vec![describe_record("a", 30)]),
        ..describe_engine()
    };
    let plan = build(&snapshot, &EVERYTHING);
    assert_eq!(plan.items.len(), 4);
    for item in &plan.items {
        assert!(
            matches!(&item.target, Target::Docker { consent: None, .. }),
            "{}",
            item.id
        );
    }
}
