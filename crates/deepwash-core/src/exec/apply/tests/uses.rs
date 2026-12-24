use std::collections::HashMap;

use super::fake_engine::{FakeEngine, TAGGED_IMAGE, describe_object, list_objects};
use super::fixtures::Workshop;
use crate::exec::EngineError;
use crate::exec::apply::live_states::LiveStates;
use crate::journal::Outcome;
use crate::model::{DockerKind, InUse, Item, Target};
use crate::safety::LiveState;

const USED_OBJECTS: [DockerKind; 3] = [DockerKind::Image, DockerKind::Network, DockerKind::Volume];

fn find_a_use(name: &str, in_use: Option<InUse>) -> FakeEngine {
    FakeEngine {
        uses: HashMap::from([(name.into(), in_use)]),
        ..FakeEngine::default()
    }
}

#[test]
fn an_object_that_found_a_user_since_the_scan_stays_and_the_others_go() {
    for kind in USED_OBJECTS {
        for found in [InUse::Yes, InUse::Unknown] {
            let workshop = list_objects(&[(kind, "sha256:taken"), (kind, "sha256:free")]);
            let engine = find_a_use("sha256:taken", Some(found));
            let applied = workshop.apply_with_engine(&engine);
            applied.explain_skip("sha256:taken");
            assert_eq!(*applied.outcome("sha256:free"), Outcome::Removed);
            let removals = engine.list_removals();
            assert_eq!(removals.len(), 1, "{kind:?}: {removals:?}");
        }
    }
}

#[test]
fn a_doubt_that_was_shown_does_not_keep_the_object() {
    let mut workshop = Workshop::new();
    let mut item = describe_object(DockerKind::Volume, "data", &[]);
    if let Target::Docker { used_elsewhere, .. } = &mut item.target {
        *used_elsewhere = InUse::Unknown;
    }
    workshop.add_item(item);
    let engine = find_a_use("data", Some(InUse::Unknown));
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!(*applied.outcome("data"), Outcome::Removed);
}

#[test]
fn an_object_that_the_engine_does_not_list_any_more_stays() {
    for (kind, expected) in [
        (DockerKind::Image, "or something was built on it since"),
        (DockerKind::Network, "no longer exists"),
        (DockerKind::Volume, "no longer exists"),
    ] {
        let workshop = list_objects(&[(kind, "sha256:1")]);
        let engine = find_a_use("sha256:1", None);
        let applied = workshop.apply_with_engine(&engine);
        let reason = applied.explain_skip("sha256:1");
        assert!(reason.contains(expected), "{reason}");
        assert!(engine.list_removals().is_empty());
    }
}

#[test]
fn the_uses_are_asked_once_after_the_containers_and_before_everything_else() {
    let workshop = list_objects(&[
        (DockerKind::Volume, "data"),
        (DockerKind::Network, "shop"),
        (DockerKind::Image, "sha256:1"),
        (DockerKind::Container, "web"),
    ]);
    let engine = FakeEngine::default();
    workshop.apply_with_engine(&engine);
    let calls = engine.list_calls();
    assert_eq!(calls[..3], ["state web", "container web", "uses"]);
    assert_eq!(calls.iter().filter(|call| *call == "uses").count(), 1);
}

#[test]
fn an_image_with_several_names_keeps_them_all_when_it_found_a_user_meanwhile() {
    for (tags, repositories) in [
        (&["app:1", "app:2"][..], &[][..]),
        (&[], &["one@sha256:9", "two@sha256:9"]),
        (&["app:1"], &["two@sha256:9"]),
    ] {
        let mut workshop = list_objects(&[(DockerKind::Image, "sha256:0")]);
        let mut image = describe_object(DockerKind::Image, TAGGED_IMAGE, tags);
        if let Target::Docker { digests, .. } = &mut image.target {
            *digests = repositories.iter().map(ToString::to_string).collect();
        }
        workshop.add_item(image);
        let engine = FakeEngine {
            new_uses: HashMap::from([(TAGGED_IMAGE.into(), InUse::Yes)]),
            ..FakeEngine::default()
        };
        let applied = workshop.apply_with_engine(&engine);
        let reason = applied.explain_skip(TAGGED_IMAGE);
        assert!(reason.contains("something uses"), "{reason}");
        assert_eq!(engine.list_removals(), ["image sha256:0"]);
    }
}

#[test]
fn an_image_with_one_name_does_not_ask_for_the_uses_again() {
    let mut workshop = list_objects(&[(DockerKind::Image, "sha256:0")]);
    workshop.add_item(describe_object(DockerKind::Image, TAGGED_IMAGE, &["app:1"]));
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!(applied.report.removed, 2);
    let calls = engine.list_calls();
    assert_eq!(calls.iter().filter(|call| *call == "uses").count(), 1);
}

#[test]
fn containers_and_the_cache_do_not_ask_for_the_uses() {
    let workshop = list_objects(&[
        (DockerKind::Container, "web"),
        (DockerKind::BuildCache, "cache"),
    ]);
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!(applied.report.removed, 2);
    assert!(!engine.list_calls().contains(&"uses".into()));
}

#[test]
fn when_the_uses_cannot_be_read_every_object_stays_and_the_cache_still_goes() {
    let workshop = list_objects(&[
        (DockerKind::Image, "sha256:1"),
        (DockerKind::Network, "shop"),
        (DockerKind::Volume, "data"),
        (DockerKind::BuildCache, "cache"),
    ]);
    let failure = EngineError::Refused {
        message: "too busy".into(),
    };
    let engine = FakeEngine {
        uses_failure: Some(failure),
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    for id in ["sha256:1", "shop", "data"] {
        assert!(applied.explain_failure(id).contains("too busy"));
    }
    assert_eq!(engine.list_removals(), ["cache every unused record"]);
}

#[test]
fn cancelling_the_question_about_the_uses_cancels_the_run() {
    let workshop = list_objects(&[(DockerKind::Volume, "data")]);
    let engine = FakeEngine {
        cancels_at_the_uses: Some(workshop.cancel.clone()),
        uses_failure: Some(EngineError::Cancelled),
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.report.cancelled);
    assert!(applied.explain_skip("data").contains("cancelled"));
    assert!(engine.list_removals().is_empty());
}

#[test]
fn an_object_whose_container_stayed_does_not_even_ask_for_the_uses() {
    let mut workshop = list_objects(&[(DockerKind::Container, "web")]);
    workshop.add_item(Item {
        blocked_by: vec!["web".into()],
        ..describe_object(DockerKind::Volume, "data", &[])
    });
    let engine = FakeEngine {
        refused: vec!["web".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    applied.explain_skip("data");
    assert_eq!(engine.list_calls(), ["state web"]);
}

#[test]
fn a_use_that_was_never_asked_is_not_taken_for_a_free_object() {
    for kind in USED_OBJECTS {
        let target = describe_object(kind, "sha256:1", &[]).target;
        let live = LiveStates::default().read(&FakeEngine::default(), &target);
        assert_eq!(live, Ok(LiveState::Unclear), "{kind:?}");
    }
}
