use std::time::Duration;

use super::fixtures::*;
use crate::model::{Item, Risk, Selection, Size, State};
use crate::providers::docker::plan::{DockerOpts, build};
use crate::providers::docker::{ContainerInfo, ContainerState, Snapshot, UsedNames};

const ID: &str = "container:one@default";

fn plan_one(change: impl FnOnce(&mut ContainerInfo)) -> Item {
    let mut container = describe_container("one", ContainerState::Exited);
    change(&mut container);
    let plan = plan_containers(vec![container]);
    let item = find(&plan, ID).clone();
    let is_ticked = Selection::preselected(&plan).holds(&item);
    assert_eq!(is_ticked, item.preselected);
    item
}

fn assert_stays_unticked(change: impl FnOnce(&mut ContainerInfo), expected_reason: &str) {
    let mut container = describe_container("one", ContainerState::Exited);
    change(&mut container);
    let plan = plan_containers(vec![container]);
    assert_not_ticked(&plan, ID, expected_reason);
    assert_eq!(find(&plan, ID).risk, Risk::Data);
}

#[test]
fn running_container_is_protected() {
    for (state, reason) in [
        (ContainerState::Running, "running"),
        (ContainerState::Paused, "paused"),
        (ContainerState::Restarting, "restarting"),
        (ContainerState::Removing, "already removing"),
    ] {
        let item = plan_one(|container| container.state = state);
        assert!(read_protection(&item).contains(reason), "{state:?}");
        assert!(!item.preselected);
        assert_eq!(item.risk, Risk::Data);
    }
}

#[test]
fn stopped_8_days_is_ticked() {
    let item = plan_one(|container| container.finished_at = days_ago(8));
    assert!(item.preselected);
    assert_eq!((item.risk, item.state), (Risk::Costly, State::Available));
    assert_eq!(item.last_used, days_ago(8));
}

#[test]
fn the_end_of_an_earlier_run_is_not_the_age_of_a_container_that_runs() {
    for state in EVERY_STATE {
        let item = plan_one(|container| container.state = state);
        let has_ended = matches!(state, ContainerState::Exited | ContainerState::Dead);
        assert_eq!(item.last_used.is_some(), has_ended, "{state:?}");
    }
}

#[test]
fn stopped_6_days_is_not() {
    let stopped_6_days_ago = |container: &mut ContainerInfo| container.finished_at = days_ago(6);
    assert_stays_unticked(stopped_6_days_ago, "less than 7 days ago");
}

#[test]
fn the_limit_is_reached_at_exactly_7_days() {
    let item = plan_one(|container| container.finished_at = days_ago(7));
    assert!(item.preselected);
    let just_before = days_ago(7).map(|date| date + Duration::from_secs(1));
    assert_stays_unticked(
        |container| container.finished_at = just_before,
        "less than 7 days ago",
    );
}

#[test]
fn the_limit_comes_from_the_options() {
    let mut container = describe_container("one", ContainerState::Exited);
    container.finished_at = days_ago(20);
    let snapshot = Snapshot {
        containers: vec![container],
        ..describe_engine()
    };
    for (stopped_days, expected) in [(0, 1), (20, 1), (21, 0), (u32::MAX, 0)] {
        let options = DockerOpts {
            stopped_days,
            ..DEFAULTS
        };
        let ticked = list_ticked(&build(&snapshot, &options)).len();
        assert_eq!(ticked, expected, "{stopped_days}");
    }
}

#[test]
fn never_started_is_unticked() {
    assert_stays_unticked(
        |container| container.state = ContainerState::Created,
        "never started",
    );
}

#[test]
fn only_an_ordinary_stopped_container_is_ticked() {
    for state in EVERY_STATE {
        let item = plan_one(|container| container.state = state);
        assert_eq!(
            item.preselected,
            state == ContainerState::Exited,
            "{state:?}"
        );
    }
    assert_stays_unticked(
        |container| container.state = ContainerState::Dead,
        "could not remove it",
    );
    assert_stays_unticked(
        |container| container.state = ContainerState::Unknown,
        "whether it runs",
    );
}

#[test]
fn a_date_that_proves_nothing_does_not_tick() {
    assert_stays_unticked(|container| container.finished_at = None, "when it stopped");
    let tomorrow = Some(now() + Duration::from_secs(86_400));
    assert_stays_unticked(
        |container| container.finished_at = tomorrow,
        "in the future",
    );
}

#[test]
fn without_the_time_of_the_engine_no_container_is_old_enough() {
    let snapshot = Snapshot {
        engine_time: None,
        containers: vec![describe_container("one", ContainerState::Exited)],
        ..describe_engine()
    };
    for stopped_days in [0, 7] {
        let options = DockerOpts {
            stopped_days,
            ..DEFAULTS
        };
        let plan = build(&snapshot, &options);
        assert_not_ticked(&plan, ID, "does not say its time");
        assert_eq!(find(&plan, ID).risk, Risk::Data);
    }
}

#[test]
fn what_would_be_lost_must_be_known() {
    assert_stays_unticked(
        |container| container.writable_bytes = Size::Unknown,
        "its own files",
    );
}

#[test]
fn the_details_show_what_would_be_lost_and_what_stays() {
    let item = plan_one(|container| {
        container.compose_project = Some("shop".into());
        container.volumes = UsedNames::all(vec!["data".into(), "logs".into()]);
        container.writable_bytes = Size::Exact(1_200_000);
    });
    for (name, expected) in [
        ("Name", "name-of-one"),
        ("Image", "app:1"),
        ("Stopped", "2025-11-24 10:00 UTC"),
        ("Own files", "1.2 MB"),
        ("Compose project", "shop"),
        ("Uses the volumes", "data, logs"),
    ] {
        assert_eq!(read_detail(&item, name), Some(expected), "{name}");
    }
    assert_eq!(item.size, Size::Exact(1_200_000));
}

#[test]
fn a_missing_detail_is_never_shown_as_empty() {
    let item = plan_one(|container| {
        container.image = None;
        container.finished_at = None;
        container.writable_bytes = Size::Unknown;
        container.volumes = UsedNames::nothing_known();
    });
    for name in ["Image", "Stopped", "Own files", "Uses the volumes"] {
        assert_eq!(read_detail(&item, name), Some("unknown"), "{name}");
    }
    assert_eq!(item.size, Size::Unknown);
}

#[test]
fn volumes_that_may_not_be_all_are_shown_as_such() {
    let item = plan_one(|container| {
        container.volumes.known = vec!["data".into()];
        container.volumes.may_be_more = true;
    });
    let shown = read_detail(&item, "Uses the volumes");
    assert_eq!(shown, Some("data, maybe others"));
}
