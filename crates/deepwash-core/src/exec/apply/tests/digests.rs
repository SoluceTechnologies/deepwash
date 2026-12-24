use super::fake_engine::{FakeEngine, TAGGED_IMAGE, describe_object};
use super::fixtures::{Applied, Workshop};
use crate::model::{DockerKind, Target};

const TAG: &str = "host:5000/team/app:1";

fn remove_image(tags: &[&str], shown: &[&str], found: &[&str]) -> (Applied, Vec<String>) {
    let workshop = describe_image(tags, shown);
    let engine = FakeEngine {
        new_digests: found.iter().map(ToString::to_string).collect(),
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    let removals = engine.list_removals();
    (applied, removals)
}

#[test]
fn a_digest_that_was_not_shown_keeps_the_image() {
    for (tags, shown, found) in [
        (&[][..], &[][..], &["precious@sha256:2"][..]),
        (&[], &["app@sha256:2"], &["app@sha256:2", "app@sha256:3"]),
        (&[TAG], &[], &["precious@sha256:1"]),
        (&[TAG], &[], &["host:5000/team/app@sha256:2"]),
        (&[TAG], &[], &["host@sha256:1"]),
    ] {
        let (applied, removals) = remove_image(tags, shown, found);
        let reason = applied.explain_skip(TAGGED_IMAGE);
        let digest = found.last().unwrap();
        assert!(reason.contains(digest), "{reason}");
        assert!(reason.contains("which the scan did not find"), "{reason}");
        assert!(removals.is_empty(), "{found:?}");
    }
}

#[test]
fn a_digest_that_was_shown_or_only_repeats_a_shown_name_keeps_nothing() {
    for (tags, shown, found) in [
        (&[][..], &["app@sha256:2"][..], &["app@sha256:2"][..]),
        (&[], &["app@sha256:2"], &[]),
        (&[TAG], &["other@sha256:2"], &["other@sha256:2"]),
        (&[TAG], &[], &["host:5000/team/app@sha256:1"]),
    ] {
        let (applied, removals) = remove_image(tags, shown, found);
        assert_eq!(applied.report.removed, 1, "{found:?}");
        assert_eq!(removals.len(), 1, "{found:?}");
    }
}

const FIRST: &str = "mirror:5000/app@sha256:9";
const SECOND: &str = "shop/app@sha256:9";

fn describe_image(tags: &[&str], shown: &[&str]) -> Workshop {
    let mut item = describe_object(DockerKind::Image, TAGGED_IMAGE, tags);
    if let Target::Docker { digests, .. } = &mut item.target {
        *digests = shown.iter().map(ToString::to_string).collect();
    }
    let mut workshop = Workshop::new();
    workshop.add_item(item);
    workshop
}

#[test]
fn an_image_known_in_several_repositories_loses_each_name_without_force() {
    for (tags, digests, expected) in [
        (&[][..], &[FIRST, SECOND][..], &[FIRST, SECOND][..]),
        (&["shop/app:1"], &[FIRST, SECOND], &["shop/app:1", FIRST]),
        (&[], &[SECOND, "shop/app@sha256:8"], &[TAGGED_IMAGE]),
        (&[], &[SECOND], &[TAGGED_IMAGE]),
    ] {
        let engine = FakeEngine {
            whole_image_goes_with: expected.last().map(ToString::to_string),
            ..FakeEngine::default()
        };
        let applied = describe_image(tags, digests).apply_with_engine(&engine);
        let expected: Vec<String> = expected
            .iter()
            .map(|name| format!("image {name}"))
            .collect();
        assert_eq!(engine.list_removals(), expected);
        assert_eq!(applied.report.removed, 1);
    }
}

#[test]
fn a_digest_that_the_engine_keeps_is_told_with_what_already_went() {
    let engine = FakeEngine {
        refused: vec![SECOND.into()],
        whole_image_goes_with: Some(SECOND.into()),
        ..FakeEngine::default()
    };
    let applied = describe_image(&[], &[FIRST, SECOND]).apply_with_engine(&engine);
    let reason = applied.explain_failure(TAGGED_IMAGE);
    assert!(reason.contains(&format!("the names '{FIRST}' of the image were removed")));
    assert!(
        reason.contains("the image itself is still there"),
        "{reason}"
    );
}

#[test]
fn a_digest_that_went_with_the_one_before_is_not_missed() {
    let third = "shop/app@sha256:99";
    let engine = FakeEngine {
        gone: vec![SECOND.into()],
        whole_image_goes_with: Some(third.into()),
        ..FakeEngine::default()
    };
    let applied = describe_image(&[], &[FIRST, SECOND, third]).apply_with_engine(&engine);
    assert_eq!(applied.report.removed, 1);
    let expected = [FIRST, third].map(|name| format!("image {name}"));
    assert_eq!(engine.list_removals(), expected);
}
