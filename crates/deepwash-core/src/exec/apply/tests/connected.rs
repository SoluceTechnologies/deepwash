use std::time::Duration;

use serde_json::json;

use super::connected_fixtures::Connected;
use crate::exec::engine::tests::fixtures::refuse_with;
use crate::journal::Outcome;
use crate::model::{Selection, Size};
use crate::providers::docker::tests::fake_engine::Reply;

#[test]
fn only_what_is_ticked_goes() {
    let mut connected = Connected::new();
    connected.add_container("recent", "running", &json!([]), &json!({}));
    connected.scan(false);
    let selection = Selection::preselected(connected.plan());
    let applied = connected.remove_selected(&selection);
    assert_eq!(
        connected.list_changes(),
        ["DELETE /containers/web", "DELETE /images/sha256:old"]
    );
    assert_eq!(applied.report.removed, 2);
    assert_eq!(applied.report.freed, Size::Estimated(100 + 500));
}

#[test]
fn order_is_containers_images_networks_volumes_cache() {
    let mut connected = Connected::new();
    let record = json!({
        "ID": "a", "Type": "regular", "InUse": false, "Shared": false, "Size": 10,
        "CreatedAt": "2024-01-01T00:00:00Z", "LastUsedAt": "2024-03-01T10:20:30Z"
    });
    let usage = json!({ "TotalCount": 1, "Items": [record] });
    connected.server.answer(
        "/system/df",
        json!({ "VolumeUsage": {}, "BuildCacheUsage": usage }),
    );
    let pruned = json!({ "CachesDeleted": ["a"], "SpaceReclaimed": 10 });
    connected.server.answer("POST /build/prune", pruned);
    connected.scan(false);
    let applied = connected.remove(&[
        "build_cache:older",
        "volume:data",
        "network:shop",
        "image:sha256:old",
        "container:web",
    ]);
    assert_eq!(
        connected.list_changes(),
        [
            "DELETE /containers/web",
            "DELETE /images/sha256:old",
            "DELETE /networks/shop",
            "DELETE /volumes/data",
            "POST /build/prune",
        ]
    );
    assert_eq!(applied.report.removed, 5);
}

#[test]
fn image_with_two_tags_removes_each_tag() {
    let mut connected = Connected::new();
    connected.list_images(&[("sha256:tools", &["tools:1", "tools:2"])]);
    let untagged = json!([{ "Untagged": "tools:1" }]);
    connected.server.answer("DELETE /images/tools:1", untagged);
    connected.scan(false);
    let applied = connected.remove(&["image:sha256:tools"]);
    assert_eq!(
        connected.list_changes(),
        ["DELETE /images/tools:1", "DELETE /images/tools:2"]
    );
    assert_eq!(applied.report.removed, 1);
}

#[test]
fn an_image_that_the_engine_keeps_without_its_names_is_a_failure() {
    let mut connected = Connected::new();
    connected.scan(false);
    let untagged = json!([{ "Untagged": "app@sha256:abc" }]);
    let route = "DELETE /images/sha256:old";
    connected.server.answer(route, untagged);
    let applied = connected.remove(&["image:sha256:old"]);
    let reason = applied.explain_failure(&connected.identify("image:sha256:old"));
    assert!(reason.contains("still there"), "{reason}");
    assert!(!reason.contains("part of the image"), "{reason}");
    assert_eq!(applied.report.freed, Size::AtLeast(0));
}

#[test]
fn partial_failure_reports_exact_counts() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected
        .server
        .reply("DELETE /volumes/logs", refuse_with(409));
    let applied = connected.remove(&["volume:data", "volume:logs", "volume:spare"]);
    let report = &applied.report;
    assert_eq!((report.removed, report.failed, report.skipped), (2, 1, 0));
    let reason = applied.explain_failure(&connected.identify("volume:logs"));
    assert!(reason.contains("in use"), "{reason}");
}

#[test]
fn an_object_that_vanishes_right_before_its_removal_is_skipped() {
    let mut connected = Connected::new();
    connected.scan(false);
    for (object, route) in [
        ("container:web", "DELETE /containers/web"),
        ("image:sha256:old", "DELETE /images/sha256:old"),
        ("network:shop", "DELETE /networks/shop"),
        ("volume:data", "DELETE /volumes/data"),
    ] {
        connected.server.reply(route, refuse_with(404));
        let applied = connected.remove(&[object]);
        let reason = applied.explain_skip(&connected.identify(object));
        assert!(reason.contains("no longer exists"), "{reason}");
    }
}

#[test]
fn an_answer_that_never_comes_is_not_known_and_the_next_item_still_goes() {
    let mut connected = Connected::new();
    connected.stop_waiting_for_removals_after(Duration::from_secs(2));
    connected.scan(false);
    connected.server.reply("DELETE /volumes/data", Reply::Never);
    let applied = connected.remove(&["volume:data", "volume:logs"]);
    let reason = applied.explain_failure(&connected.identify("volume:data"));
    assert!(reason.contains("is not known"), "{reason}");
    let next = connected.identify("volume:logs");
    assert_eq!(*applied.outcome(&next), Outcome::Removed);
}

#[test]
fn what_a_container_used_stays_when_its_removal_is_not_known() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected
        .server
        .reply("DELETE /containers/web", Reply::HangsUp);
    let applied = connected.remove(&["container:web", "image:sha256:app"]);
    applied.explain_failure(&connected.identify("container:web"));
    applied.explain_skip(&connected.identify("image:sha256:app"));
    assert_eq!(connected.list_changes(), ["DELETE /containers/web"]);
}

#[test]
fn an_engine_that_stops_halfway_fails_the_rest_without_a_doubt() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected.server.stop();
    let applied = connected.remove(&["container:web", "volume:data", "network:shop"]);
    assert_eq!(applied.report.failed, 3);
    for object in ["container:web", "volume:data", "network:shop"] {
        let reason = applied.explain_failure(&connected.identify(object));
        assert!(!reason.contains("not known"), "{reason}");
    }
    assert!(connected.list_changes().is_empty());
}

#[test]
fn a_sandbox_refuses_every_object_of_a_real_engine() {
    let mut connected = Connected::new();
    connected.scan(true);
    let sandbox = connected.workshop.home.create_folder("projects/sandbox");
    connected.workshop.sandbox = Some(sandbox);
    let mut selection = Selection::default();
    let items = connected.plan().items.iter();
    let ids: Vec<String> = items.map(|item| item.id.clone()).collect();
    assert!(ids.len() >= 8, "{ids:?}");
    let refused = selection.tick_what_may_go(connected.plan(), &ids);
    assert!(refused.is_empty(), "{refused:?}");
    let applied = connected.remove_selected(&selection);
    assert_eq!(applied.report.removed, 0);
    assert_eq!(applied.report.skipped as usize, ids.len());
    assert!(connected.list_changes().is_empty());
}
