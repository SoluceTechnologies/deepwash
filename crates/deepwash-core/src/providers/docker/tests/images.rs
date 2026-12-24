use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{at_second, read_snapshot};
use crate::exec::EngineError;
use crate::model::Size;
use crate::providers::docker::{ImageInfo, InUse, NetworkInfo};

pub fn describe_image(id: &str, tags: &[&str], size: i64, shared: i64) -> Value {
    json!({
        "Id": id,
        "ParentId": "",
        "RepoTags": tags,
        "RepoDigests": ["app@sha256:abc"],
        "Created": 1_700_000_000,
        "Size": size,
        "SharedSize": shared,
        "Labels": null,
        "Containers": -1
    })
}

fn read_images(images: &[Value], dangling: &[Value]) -> Vec<ImageInfo> {
    let server = FakeEngine::start("1.57");
    server.answer("/images/json", json!(images));
    server.answer("/images/json?dangling", json!(dangling));
    read_snapshot(&server).unwrap().images
}

#[test]
fn an_image_with_several_tags_keeps_them_all() {
    let image = describe_image("sha256:1", &["app:1", "app:latest"], 900, 400);
    let images = read_images(&[image], &[]);
    assert_eq!(
        images,
        [ImageInfo {
            id: "sha256:1".into(),
            tags: vec!["app:1".into(), "app:latest".into()],
            digests: vec!["app@sha256:abc".into()],
            dangling: false,
            in_use: InUse::No,
            used_elsewhere: InUse::No,
            size: Size::Exact(900),
            shared: Size::Exact(400),
            created: Some(at_second(1_700_000_000)),
        }]
    );
}

#[test]
fn only_the_engine_says_that_an_image_without_a_tag_is_dangling() {
    let left_over = describe_image("sha256:1", &[], 1, 0);
    let pulled_by_digest = describe_image("sha256:2", &[], 1, 0);
    let old_spelling = describe_image("sha256:3", &["<none>:<none>"], 1, 0);
    let dangling = [left_over.clone(), old_spelling.clone()];
    let images = read_images(&[left_over, pulled_by_digest, old_spelling], &dangling);
    assert!(images.iter().all(|image| image.tags.is_empty()));
    let dangling: Vec<bool> = images.iter().map(|image| image.dangling).collect();
    assert_eq!(dangling, [true, false, true]);
}

#[test]
fn a_digest_that_stands_for_none_is_left_out() {
    let mut image = describe_image("sha256:1", &[], 1, 0);
    image["RepoDigests"] = json!(["<none>@<none>"]);
    let images = read_images(std::slice::from_ref(&image), std::slice::from_ref(&image));
    assert!(images[0].digests.is_empty());
}

#[test]
fn an_image_that_has_a_tag_is_never_dangling() {
    let image = describe_image("sha256:1", &["app:1"], 1, 0);
    let images = read_images(std::slice::from_ref(&image), std::slice::from_ref(&image));
    assert!(!images[0].dangling);
}

#[test]
fn sizes_that_were_not_computed_are_unknown() {
    let images = read_images(&[describe_image("sha256:1", &["app:1"], -1, -1)], &[]);
    assert_eq!(images[0].size, Size::Unknown);
    assert_eq!(images[0].shared, Size::Unknown);
}

#[test]
fn an_image_without_a_real_date_has_none() {
    for date in [0, -62_135_596_800_i64] {
        let mut image = describe_image("sha256:1", &["app:1"], 1, 0);
        image["Created"] = json!(date);
        assert_eq!(read_images(&[image], &[])[0].created, None);
    }
}

#[test]
fn a_list_that_is_cut_or_not_json_refuses_the_snapshot() {
    for path in [
        "/images/json",
        "/images/json?dangling",
        "/volumes",
        "/networks",
        "/containers/json",
    ] {
        for reply in [Reply::CutInTheMiddle, Reply::Text("[{]".into())] {
            let server = FakeEngine::start("1.57");
            server.reply(path, reply.clone());
            let error = read_snapshot(&server).unwrap_err();
            let is_explained = match reply {
                Reply::CutInTheMiddle => matches!(error, EngineError::ConnectionLost { .. }),
                _ => matches!(error, EngineError::UnexpectedAnswer { .. }),
            };
            assert!(is_explained, "{path} {reply:?}: {error}");
        }
    }
}

#[test]
fn networks_of_the_engine_are_marked() {
    let server = FakeEngine::start("1.57");
    let names = [
        "bridge",
        "host",
        "none",
        "shop",
        "docker_gwbridge",
        "podman",
    ];
    let mut networks: Vec<Value> = names
        .iter()
        .map(|name| json!({ "Id": format!("id of {name}"), "Name": name }))
        .collect();
    networks.push(json!({ "Id": "id of entry", "Name": "entry", "Ingress": true }));
    server.answer("/networks", json!(networks));
    let found = read_snapshot(&server).unwrap().networks;
    assert_eq!(
        found[3],
        NetworkInfo {
            id: "id of shop".into(),
            name: "shop".into(),
            builtin: false,
            in_use: InUse::No,
            used_elsewhere: InUse::No
        }
    );
    let builtin: Vec<bool> = found.iter().map(|network| network.builtin).collect();
    assert_eq!(builtin, [true, true, true, false, true, false, true]);
}

#[test]
fn every_digest_of_an_image_without_a_tag_is_found_when_the_list_gives_one() {
    let digests = ["mirror/app@sha256:1", "shop/app@sha256:1"];
    let describe = |id: &str, tags: &[&str], listed: &[&str]| {
        let mut image = describe_image(id, tags, 900, 0);
        image["RepoDigests"] = json!(listed);
        image
    };
    let server = FakeEngine::start("1.57");
    let listed = json!([
        describe("sha256:1", &[], &digests[..1]),
        describe("sha256:2", &["app:1"], &["app@sha256:2"]),
        describe("sha256:3", &[], &["other/app@sha256:9"]),
        describe("sha256:4", &[], &["gone/app@sha256:4"]),
    ]);
    server.answer("/images/json", listed);
    let inspected = json!({ "Id": "sha256:1", "RepoTags": [], "RepoDigests": digests });
    server.answer("/images/sha256:1/json", inspected);
    let snapshot = read_snapshot(&server).unwrap();
    let found = snapshot.images.iter().map(|image| image.digests.clone());
    let expected = [
        &digests[..],
        &["app@sha256:2"],
        &["other/app@sha256:9"],
        &["gone/app@sha256:4"],
    ];
    assert_eq!(found.collect::<Vec<_>>(), expected);
    let requests = server.list_requests();
    let is_inspection = |path: &&String| path.contains("/images/sha256:");
    assert_eq!(requests.iter().filter(is_inspection).count(), 2);
}
