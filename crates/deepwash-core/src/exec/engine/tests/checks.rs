use serde_json::json;

use super::fixtures::{refuse_with, start_connected};
use crate::exec::{EngineOps, FoundImage, FoundVolume};

#[test]
fn an_image_is_found_with_its_identifier_and_its_names() {
    let (server, engine) = start_connected("1.57");
    for (tags, expected) in [
        (json!(["app:1", "app:2"]), vec!["app:1", "app:2"]),
        (json!(["<none>:<none>"]), vec![]),
        (json!(null), vec![]),
    ] {
        let answer = json!({
            "Id": "sha256:1", "RepoTags": tags, "RepoDigests": ["app@sha256:2", "<none>@<none>"]
        });
        server.answer("/images/team/app:1/json", answer);
        let found = engine.find_image("team/app:1").unwrap().unwrap();
        let tags = expected.into_iter().map(str::to_string).collect();
        let id = "sha256:1".into();
        let digests = vec!["app@sha256:2".into()];
        assert_eq!(found, FoundImage { id, tags, digests });
    }
}

#[test]
fn an_image_without_an_identifier_is_an_answer_that_cannot_be_used() {
    let (server, engine) = start_connected("1.57");
    server.answer("/images/app:1/json", json!({ "RepoTags": ["app:1"] }));
    assert!(engine.find_image("app:1").is_err());
}

#[test]
fn a_volume_is_found_with_its_date_as_it_was_written() {
    let (server, engine) = start_connected("1.57");
    let written = "2026-01-01T10:00:00.123456789+01:00";
    for (date, expected) in [(json!(written), Some(written)), (json!(""), None)] {
        let answer = json!({
            "Name": "data", "Driver": "local", "Mountpoint": "/made/up",
            "Labels": {}, "Scope": "local", "Options": {}, "CreatedAt": date
        });
        server.answer("/volumes/data", answer);
        let created = expected.map(str::to_string);
        assert_eq!(
            engine.find_volume("data"),
            Ok(Some(FoundVolume { created }))
        );
    }
}

#[test]
fn only_a_missing_object_is_none() {
    let (server, engine) = start_connected("1.57");
    assert_eq!(engine.find_image("app:1"), Ok(None));
    assert_eq!(engine.find_volume("data"), Ok(None));
    server.reply("/images/app:1/json", refuse_with(500));
    server.reply("/volumes/data", refuse_with(500));
    assert!(engine.find_image("app:1").is_err());
    assert!(engine.find_volume("data").is_err());
}
