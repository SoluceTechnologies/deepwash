use serde_json::json;

use super::connected_fixtures::Connected;
use super::fake_engine::{FakeEngine, describe_object, list_objects};
use crate::exec::EngineError;
use crate::model::DockerKind::{self, BuildCache, Container, Image, Network, Volume};
use crate::model::{CancelToken, State, Target};
use crate::providers::docker::tests::fake_engine::Reply;

const REPLACED: &str = "another container engine took the place";
const NOT_IDENTIFIED: &str = "does not say which one it is";
const EVERY_KIND: [(DockerKind, &str); 5] = [
    (Container, "container"),
    (Image, "sha256:image"),
    (Network, "network"),
    (Volume, "volume"),
    (BuildCache, "older"),
];

fn same() -> Option<String> {
    Some("made-up".into())
}

fn assert_nothing_goes(engine: &FakeEngine, reason: &str) {
    let applied = list_objects(&EVERY_KIND).apply_with_engine(engine);
    assert_eq!(engine.list_removals(), [""; 0]);
    assert_eq!(applied.report.skipped, 5);
    for (_, name) in EVERY_KIND {
        let explained = applied.explain_skip(name);
        assert!(explained.contains(reason), "{name}: {explained}");
    }
}

#[test]
fn nothing_goes_from_an_engine_that_took_the_place_of_the_scanned_one() {
    let engine = FakeEngine::default();
    *engine.identities.borrow_mut() = vec![Some("another".into())];
    assert_nothing_goes(&engine, REPLACED);
}

#[test]
fn nothing_goes_from_an_engine_that_stops_saying_which_one_it_is() {
    let engine = FakeEngine::default();
    *engine.identities.borrow_mut() = vec![None];
    assert_nothing_goes(&engine, NOT_IDENTIFIED);
}

#[test]
fn nothing_goes_when_the_scan_did_not_learn_which_engine_it_was() {
    let mut item = describe_object(Container, "container", &[]);
    if let Target::Docker {
        engine_identity, ..
    } = &mut item.target
    {
        *engine_identity = None;
    }
    let mut workshop = list_objects(&[]);
    workshop.add_item(item);
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!(engine.list_removals(), [""; 0]);
    assert!(applied.explain_skip("container").contains(NOT_IDENTIFIED));
}

#[test]
fn an_engine_replaced_during_the_run_keeps_its_images_and_its_cache() {
    for (kind, name) in [(Image, "sha256:image"), (BuildCache, "older")] {
        let engine = FakeEngine::default();
        *engine.identities.borrow_mut() = vec![Some("another".into()), same()];
        let applied =
            list_objects(&[(Container, "container"), (kind, name)]).apply_with_engine(&engine);
        assert_eq!(engine.list_removals(), ["container container"]);
        assert!(applied.explain_skip(name).contains(REPLACED));
    }
}

#[test]
fn an_engine_that_cannot_be_asked_which_one_it_is_loses_nothing() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected.server.stop();
    let applied = connected.remove(&["volume:data", "image:sha256:old"]);
    assert_eq!(applied.report.failed, 2);
    assert_eq!(connected.list_changes(), [""; 0]);
}

#[test]
fn another_engine_at_the_same_address_keeps_everything() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected.server.identify("another-engine");
    let applied = connected.remove(&["volume:data", "image:sha256:old", "network:shop"]);
    assert_eq!(connected.list_changes(), [""; 0]);
    assert_eq!(applied.report.skipped, 3);
}

#[test]
fn an_engine_replaced_during_the_scan_gives_no_list() {
    let connected = Connected::new();
    connected.server.identify("another-engine");
    let scanned = connected.engine.snapshot(&CancelToken::new());
    let Err(error @ EngineError::Replaced { .. }) = scanned else {
        panic!("this scan must fail");
    };
    assert!(!error.to_string().contains("since the scan"), "{error}");
}

#[test]
fn an_engine_without_an_identity_offers_nothing_even_with_all() {
    let mut connected = Connected::new();
    connected.server.answer("/info", json!({ "ID": "" }));
    connected.connect_again();
    for all in [false, true] {
        connected.scan(all);
        assert!(!connected.plan().items.is_empty());
        for item in &connected.plan().items {
            assert!(!item.preselected, "{item:?}");
            let State::Skipped(reason) = &item.state else {
                panic!("{item:?}");
            };
            let reason = &reason.text;
            assert!(reason.contains("which one it is"), "{reason}");
        }
    }
}

#[test]
fn the_reason_why_an_engine_does_not_say_which_one_it_is_is_told() {
    let mut connected = Connected::new();
    let broken = Reply::Json(500, json!({ "message": "the storage is broken" }));
    connected.server.reply("/info", broken);
    connected.connect_again();
    let objection = connected.engine.find_objection().unwrap().to_string();
    assert!(objection.contains("which one it is"), "{objection}");
    assert!(objection.contains("the storage is broken"), "{objection}");
}

#[cfg(unix)]
#[test]
fn a_short_link_to_a_socket_with_a_long_path_can_be_used() {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    const LONGER_THAN_A_SOCKET_ADDRESS: usize = 120;

    let mut connected = Connected::new();
    let folder = tempfile::TempDir::new().unwrap();
    let deep = folder.path().join("a".repeat(LONGER_THAN_A_SOCKET_ADDRESS));
    fs::create_dir(&deep).unwrap();
    let socket = connected.server.host.strip_prefix("unix://").unwrap();
    fs::rename(Path::new(socket), deep.join("s")).unwrap();
    let link = folder.path().join("l");
    symlink(deep.join("s"), &link).unwrap();
    connected.connect_through(&link);
    connected.scan(false);
    let applied = connected.remove(&["volume:data"]);
    assert_eq!(applied.report.removed, 1);
}

#[cfg(unix)]
#[test]
fn a_link_that_moves_to_another_engine_never_reaches_it() {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use crate::journal::Outcome;

    let mut connected = Connected::new();
    let other = Connected::new();
    let folder = tempfile::TempDir::new().unwrap();
    let link = folder.path().join("docker.sock");
    let locate = |server: &str| Path::new(server.strip_prefix("unix://").unwrap()).to_owned();
    symlink(locate(&connected.server.host), &link).unwrap();
    connected.connect_through(&link);
    connected.scan(false);
    fs::remove_file(&link).unwrap();
    symlink(locate(&other.server.host), &link).unwrap();
    let asked_before = other.server.list_requests().len();
    let applied = connected.remove(&["volume:data"]);
    assert_eq!(
        *applied.outcome(&connected.identify("volume:data")),
        Outcome::Removed
    );
    assert_eq!(other.server.list_requests().len(), asked_before);
    assert_eq!(connected.list_changes(), ["DELETE /volumes/data"]);
}
