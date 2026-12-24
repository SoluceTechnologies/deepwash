use super::fake_engine::{FakeEngine, TAGGED_IMAGE, describe_object};
use super::fixtures::{Applied, Workshop};
use crate::model::{DockerKind, Target};

const TAG: &str = "host:5000/team/app:1";

fn remove_image(tags: &[&str], shown: &[&str], found: &[&str]) -> (Applied, Vec<String>) {
    let mut item = describe_object(DockerKind::Image, TAGGED_IMAGE, tags);
    if let Target::Docker { digests, .. } = &mut item.target {
        *digests = shown.iter().map(ToString::to_string).collect();
    }
    let mut workshop = Workshop::new();
    workshop.add_item(item);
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
        assert!(reason.contains("no longer what the scan found"), "{reason}");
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
