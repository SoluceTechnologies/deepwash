use std::num::NonZeroU64;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::json;

use super::fixtures::{
    PERMITTED, clear_cache, clear_running_container, describe_deleted_image, list_removals,
    remove_container, remove_every_cache_record, remove_image, remove_network, remove_volume,
    start_connected,
};
use crate::exec::{EngineError, EngineOps, ImageRemoval};
use crate::model::{CacheAge, CacheLimit, Size};
use crate::providers::docker::tests::fake_engine::Reply;
use crate::providers::docker::tests::fixtures::connect;
use crate::providers::docker::tests::podman::start_podman;

const A_WEEK: Option<NonZeroU64> = NonZeroU64::new(604_801);
const A_WEEK_AGO: CacheLimit = CacheLimit::UnusedSince {
    moment: UNIX_EPOCH,
    shown_age: Duration::from_secs(604_800),
};

#[test]
fn volumes_are_never_removed_with_a_container() {
    let (server, engine) = start_connected("1.57");
    server.reply("DELETE /containers/one", Reply::Nothing(204));
    remove_container(&engine, "one").unwrap();
    assert_eq!(
        server.list_changes(),
        ["DELETE /v1.57/containers/one?v=false&force=false&link=false"]
    );
}

#[test]
fn only_a_permit_forces_and_only_for_its_own_container() {
    let (server, engine) = start_connected("1.57");
    let route = format!("DELETE /containers/{PERMITTED}");
    server.reply(&route, Reply::Nothing(204));
    let cleared = clear_running_container();
    let permit = cleared.force_permit().unwrap();
    engine.remove_running_container(permit).unwrap();
    assert_eq!(
        server.list_changes(),
        ["DELETE /v1.57/containers/sha256:abc?v=false&force=true&link=false"]
    );
}

#[test]
fn an_image_goes_without_force_and_without_its_parents() {
    let (server, engine) = start_connected("1.44");
    server.answer("DELETE /images/app:1", describe_deleted_image());
    assert_eq!(remove_image(&engine, "app:1"), Ok(ImageRemoval::WholeImage));
    assert_eq!(
        server.list_changes(),
        ["DELETE /v1.44/images/app:1?force=false&noprune=true"]
    );
}

#[test]
fn an_image_that_only_lost_a_name_is_told_from_one_that_is_gone() {
    let (server, engine) = start_connected("1.57");
    for answer in [json!([{ "Untagged": "app:1" }]), json!([])] {
        server.answer("DELETE /images/app:1", answer);
        assert_eq!(
            remove_image(&engine, "app:1"),
            Ok(ImageRemoval::OnlyTheName)
        );
    }
}

#[test]
fn a_volume_and_a_network_go_without_force() {
    let (server, engine) = start_connected("1.57");
    server.reply("DELETE /volumes/data", Reply::Nothing(204));
    server.reply("DELETE /networks/net1", Reply::Nothing(204));
    remove_volume(&engine, "data").unwrap();
    remove_network(&engine, "net1").unwrap();
    assert_eq!(
        server.list_changes(),
        [
            "DELETE /v1.57/volumes/data?force=false",
            "DELETE /v1.57/networks/net1"
        ]
    );
}

#[test]
fn the_age_of_the_cache_is_sent_as_a_duration_and_no_age_means_no_filter() {
    let (server, engine) = start_connected("1.42");
    server.answer("POST /build/prune", json!({ "SpaceReclaimed": 5_000 }));
    let week = CacheAge::SecondsOrMore(A_WEEK.unwrap());
    let cleared = clear_cache(&engine, A_WEEK_AGO);
    assert_eq!(
        engine.prune_cache(&cleared, week),
        Ok(Size::Estimated(5_000))
    );
    remove_every_cache_record(&engine).unwrap();
    assert_eq!(
        server.list_changes(),
        [
            "POST /v1.42/build/prune?all=true&filters=%7B%22until%22%3A%5B%22604861s%22%5D%7D",
            "POST /v1.42/build/prune?all=true"
        ]
    );
}

#[test]
fn a_freed_size_that_the_engine_does_not_say_is_unknown() {
    let (server, engine) = start_connected("1.57");
    for answer in [json!({}), json!({ "SpaceReclaimed": -1 })] {
        server.answer("POST /build/prune", answer);
        assert_eq!(remove_every_cache_record(&engine), Ok(Size::Unknown));
    }
}

#[test]
fn podman_is_never_asked_to_empty_a_build_cache() {
    let server = start_podman();
    let engine = connect(&server).unwrap();
    server.answer("POST /build/prune", json!({ "SpaceReclaimed": 5 }));
    let refused = remove_every_cache_record(&engine);
    assert!(matches!(refused, Err(EngineError::Unsupported { .. })));
    assert!(server.list_changes().is_empty());
}

#[test]
fn each_removal_sends_exactly_one_request() {
    for removal in list_removals() {
        let (server, engine) = start_connected("1.57");
        server.reply(removal.route, removal.done);
        (removal.run)(&engine).unwrap();
        assert_eq!(server.list_changes().len(), 1, "{}", removal.route);
    }
}
