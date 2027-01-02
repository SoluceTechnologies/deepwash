use serde_json::json;

use super::fixtures::{
    describe_deleted_image, remove_container, remove_image, remove_network, remove_volume,
    start_connected,
};
use crate::exec::{EngineError, EngineOps};
use crate::providers::docker::tests::fake_engine::Reply;

const NAMES_IN_ONE_SEGMENT: [(&str, &str); 7] = [
    ("a/b", "a%2Fb"),
    ("a%2Fb", "a%252Fb"),
    ("a?force=true", "a%3Fforce%3Dtrue"),
    ("a#b", "a%23b"),
    ("a b", "a%20b"),
    ("a\r\nDELETE /b", "a%0D%0ADELETE%20%2Fb"),
    ("--force", "--force"),
];

#[test]
fn a_hostile_name_stays_inside_its_own_part_of_the_path() {
    for (name, written) in NAMES_IN_ONE_SEGMENT {
        let (server, engine) = start_connected("1.57");
        for kind in ["containers", "volumes", "networks"] {
            server.reply(&format!("DELETE /{kind}/{written}"), Reply::Nothing(204));
        }
        remove_container(&engine, name).unwrap();
        remove_volume(&engine, name).unwrap();
        remove_network(&engine, name).unwrap();
        assert_eq!(
            server.list_changes(),
            [
                format!("DELETE /v1.57/containers/{written}?v=false&force=false&link=false"),
                format!("DELETE /v1.57/volumes/{written}?force=false"),
                format!("DELETE /v1.57/networks/{written}"),
            ],
            "{name:?}"
        );
    }
}

#[test]
fn an_image_name_keeps_its_separators_and_nothing_else() {
    for (name, written) in [
        ("host:5000/team/app:1", "host:5000/team/app:1"),
        ("app?force=true#b", "app%3Fforce%3Dtrue%23b"),
        ("app%2F..%2Fb", "app%252F..%252Fb"),
    ] {
        let (server, engine) = start_connected("1.57");
        let route = format!("DELETE /images/{written}");
        server.answer(&route, describe_deleted_image());
        remove_image(&engine, name).unwrap();
        let expected = format!("DELETE /v1.57/images/{written}?force=false&noprune=true");
        assert_eq!(server.list_changes(), [expected]);
    }
}

#[test]
fn a_name_that_leads_elsewhere_or_is_empty_is_never_sent() {
    let (server, engine) = start_connected("1.57");
    let asked_before = server.list_requests().len();
    for name in ["", ".", "..", "a/../b", "../containers/one", "a/."] {
        let failures = [
            remove_container(&engine, name).unwrap_err(),
            remove_volume(&engine, name).unwrap_err(),
            remove_network(&engine, name).unwrap_err(),
            remove_image(&engine, name).unwrap_err(),
            engine.container_state(name).unwrap_err(),
            engine.find_image(name).unwrap_err(),
            engine.find_volume(name).unwrap_err(),
        ];
        for error in failures {
            assert_eq!(error, EngineError::UnusableName { name: name.into() });
        }
    }
    assert_eq!(server.list_requests().len(), asked_before);
}

#[test]
fn a_volume_that_answers_under_another_name_is_not_the_one_that_was_shown() {
    let (server, engine) = start_connected("1.57");
    let other = json!({
        "Name": "data-of-someone", "Driver": "local", "Mountpoint": "/made/up",
        "Labels": {}, "Scope": "local", "Options": {}, "CreatedAt": "2026-01-01T10:00:00Z"
    });
    server.answer("/volumes/data", other);
    assert_eq!(engine.find_volume("data"), Ok(None));
}
