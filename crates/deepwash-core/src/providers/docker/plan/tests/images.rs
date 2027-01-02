use super::fixtures::*;
use crate::model::{Item, Plan, Risk, Selection, Size, Target};
use crate::providers::docker::{ImageInfo, InUse, Snapshot};

const FROM: &str = "Repository and digest";
const ID: &str = "image:sha256:app@default";

fn plan_images(images: Vec<ImageInfo>) -> Plan {
    plan(&Snapshot {
        images,
        ..describe_engine()
    })
}

fn plan_one(image: ImageInfo) -> Item {
    find(&plan_images(vec![image]), ID).clone()
}

#[test]
fn dangling_image_is_ticked() {
    let plan = plan_images(vec![describe_dangling_image("sha256:app")]);
    assert_eq!(list_ticked(&plan), [ID]);
    assert_eq!(find(&plan, ID).risk, Risk::Safe);
}

#[test]
fn the_digests_of_an_image_are_part_of_what_was_agreed_to() {
    let item = plan_one(ImageInfo {
        digests: vec!["app@sha256:1".into()],
        ..describe_dangling_image("sha256:app")
    });
    let Target::Docker { digests, .. } = &item.target else {
        panic!("an image was expected");
    };
    assert_eq!(*digests, ["app@sha256:1".into()].into());
}

#[test]
fn an_unused_image_with_only_a_digest_is_ticked_and_says_where_it_comes_from() {
    let describe = |digests: &[&str]| {
        let digest_names = digests.iter().map(ToString::to_string).collect();
        plan_one(ImageInfo {
            digest_names,
            ..describe_dangling_image("sha256:app")
        })
    };
    let item = describe(&["shop/app@sha256:1", "mirror:5000/app@sha256:1"]);
    assert!(item.preselected);
    assert_eq!(item.risk, Risk::Safe);
    let expected = "image without a tag, from shop/app, mirror:5000/app, app";
    assert_eq!(item.label, expected);
    let expected = "shop/app@sha256:1, mirror:5000/app@sha256:1";
    assert_eq!(read_detail(&item, FROM), Some(expected));

    let many = ["a@1", "b@1", "c@1", "d@1", "e@1", "f@1", "a@2"];
    let item = describe(&many);
    let expected = "image without a tag, from a, b, c, d, e and 1 more, app";
    assert_eq!(item.label, expected);
    let expected = many.join(", ");
    assert_eq!(read_detail(&item, FROM), Some(&*expected));
    let Target::Docker { refs, .. } = &item.target else {
        panic!("an image was expected");
    };
    assert_eq!(*refs, many.map(String::from).into());

    let item = describe(&["evil\u{1b}[2J\n@sha256:1"]);
    let detail = read_detail(&item, FROM).unwrap();
    for text in [&item.label, detail] {
        assert!(!text.contains(['\u{1b}', '\n']), "{text:?}");
    }
    assert_eq!(read_detail(&describe(&[]), FROM), None);
}

#[test]
fn tagged_image_is_unticked_data() {
    let plan = plan_images(vec![describe_tagged_image("sha256:app", &["app:1"])]);
    assert_not_ticked(&plan, ID, "it has a name");
    assert_eq!(find(&plan, ID).risk, Risk::Data);
}

#[test]
fn an_image_without_a_name_that_the_engine_does_not_call_dangling_stays() {
    let plan = plan_images(vec![describe_tagged_image("sha256:app", &[])]);
    assert_not_ticked(&plan, ID, "does not call it dangling");
    assert_eq!(find(&plan, ID).risk, Risk::Data);
}

#[test]
fn a_name_wins_over_what_the_engine_calls_dangling() {
    let plan = plan_images(vec![ImageInfo {
        dangling: true,
        ..describe_tagged_image("sha256:app", &["app:1"])
    }]);
    assert_not_ticked(&plan, ID, "it has a name");
}

#[test]
fn an_unknown_use_keeps_a_dangling_image_even_from_select_all() {
    let plan = plan_images(vec![ImageInfo {
        in_use: InUse::Unknown,
        ..describe_dangling_image("sha256:app")
    }]);
    assert_not_ticked(&plan, ID, "whether something uses it");
    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(selection, Selection::default());
}

#[test]
fn an_image_with_three_tags_is_one_item_that_keeps_them_all() {
    let tags = ["app:2", "app:1", "app:latest"];
    let item = plan_one(describe_tagged_image("sha256:app", &tags));
    assert_eq!(item.label, "app:2, app:1, app:latest");
    let Target::Docker { id, refs, .. } = &item.target else {
        panic!("an image is an engine object");
    };
    assert_eq!(id, "sha256:app");
    assert_eq!(*refs, tags.map(String::from).into());
}

#[test]
fn shared_layers_are_not_counted_and_the_rest_is_an_estimate() {
    let item = plan_one(describe_dangling_image("sha256:app"));
    assert_eq!(item.size, Size::Estimated(500));
    assert_eq!(read_detail(&item, "Whole size"), Some("900 B"));
    assert_eq!(
        read_detail(&item, "Shared with other images"),
        Some("400 B")
    );
}

#[test]
fn the_total_of_two_images_that_share_layers_is_an_estimate() {
    let images = ["sha256:one", "sha256:two"].map(describe_dangling_image);
    let plan = plan_images(images.into());
    let selection = Selection::preselected(&plan);
    assert_eq!(list_ticked(&plan).len(), 2);
    assert_eq!(selection.total(&plan), Size::Estimated(1_000));
}

#[test]
fn an_unknown_part_makes_the_size_unknown_and_not_zero_or_whole() {
    let known = Size::Exact(900);
    for (size, shared) in [
        (known, Size::Unknown),
        (Size::Unknown, known),
        (Size::Unknown, Size::Unknown),
        (Size::Exact(400), known),
    ] {
        let image = describe_dangling_image("sha256:app");
        let item = plan_one(ImageInfo {
            size,
            shared,
            ..image
        });
        assert_eq!(item.size, Size::Unknown, "{size:?} {shared:?}");
        assert!(item.preselected);
    }
}

#[test]
fn the_creation_date_is_shown_and_never_taken_for_a_last_use() {
    let item = plan_one(describe_dangling_image("sha256:app"));
    assert_eq!(item.last_used, None);
    assert_eq!(read_detail(&item, "Created"), Some("2025-10-25 10:00 UTC"));
}

#[test]
fn an_image_stored_by_its_digest_is_costly_and_only_select_all_takes_it() {
    let stored = ImageInfo {
        digest_names: vec!["shop/app@sha256:1".into()],
        is_stored_by_digest: true,
        ..describe_tagged_image("sha256:app", &[])
    };
    let plan = plan_images(vec![stored.clone()]);
    assert_not_ticked(&plan, ID, "somebody may have asked for it by that digest");
    assert_eq!(find(&plan, ID).risk, Risk::Costly);
    let mut selection = Selection::preselected(&plan);
    selection.select_all(&plan);
    assert!(selection.holds(find(&plan, ID)));

    let plan = plan_images(vec![ImageInfo {
        in_use: InUse::Unknown,
        ..stored
    }]);
    assert_eq!(find(&plan, ID).risk, Risk::Data);
}

#[test]
fn a_name_by_digest_beside_a_tag_is_shown_and_goes_too() {
    let item = plan_one(ImageInfo {
        digest_names: vec!["mirror/app@sha256:1".into()],
        ..describe_tagged_image("sha256:app", &["host:5000/app:1"])
    });
    assert_eq!(item.label, "host:5000/app:1");
    assert_eq!(read_detail(&item, FROM), Some("mirror/app@sha256:1"));
    let Target::Docker { refs, .. } = &item.target else {
        panic!("an image was expected");
    };
    assert_eq!(refs.len(), 2);
}
