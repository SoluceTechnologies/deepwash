use std::fs;
use std::os::unix::fs::symlink;
use std::panic::catch_unwind;
use std::path::{Path, PathBuf};

use deepwash_fake_engine::{FakeEngine, Stock};
use tempfile::TempDir;

use super::throwaway::{MARKER, open_throwaway_engine};
use super::unable::Unable;

fn locate(engine: &FakeEngine) -> PathBuf {
    engine.host.strip_prefix("unix://").unwrap().into()
}

fn mark(engine: &FakeEngine) -> PathBuf {
    let socket = locate(engine);
    fs::write(socket.with_file_name(MARKER), "").unwrap();
    socket
}

fn explain_refusal(socket: &Path) -> String {
    let opened = open_throwaway_engine(socket);
    opened.err().expect("this engine must be refused")
}

#[test]
fn an_empty_and_marked_engine_is_accepted() {
    let engine = FakeEngine::start("1.57");
    assert!(open_throwaway_engine(&mark(&engine)).is_ok());
    assert_eq!(engine.list_changes(), [""; 0]);
}

#[test]
fn an_engine_without_the_marker_is_refused_before_any_question() {
    let engine = FakeEngine::start("1.57");
    let reason = explain_refusal(&locate(&engine));
    assert!(reason.contains(MARKER), "{reason}");
    assert_eq!(engine.list_requests(), [""; 0]);
}

#[test]
fn the_marker_beside_a_link_does_not_count() {
    let engine = FakeEngine::start("1.57");
    let folder = TempDir::new().unwrap();
    let link = folder.path().join("engine.sock");
    symlink(locate(&engine), &link).unwrap();
    fs::write(folder.path().join(MARKER), "").unwrap();
    let reason = explain_refusal(&link);
    assert!(reason.contains(MARKER), "{reason}");
    assert_eq!(engine.list_requests(), [""; 0]);
}

#[test]
fn the_places_of_the_usual_engines_are_refused_by_name_and_through_a_link() {
    for place in ["/run/made-up/a.sock", "/var/run/made-up/a.sock"] {
        let reason = explain_refusal(Path::new(place));
        assert!(reason.contains("usual engine"), "{reason}");
    }
    let folder = TempDir::new().unwrap();
    let link = folder.path().join("innocent");
    symlink("/run", &link).unwrap();
    fs::write(folder.path().join(MARKER), "").unwrap();
    let reason = explain_refusal(&link);
    assert!(reason.contains("usual engine"), "{reason}");
}

#[test]
fn an_engine_that_holds_one_thing_of_any_kind_is_refused_unchanged() {
    let full = Stock::usual;
    let only = |keep: fn(&mut Stock, Stock)| {
        let mut stock = Stock::empty();
        keep(&mut stock, full());
        stock
    };
    let cases = [
        (
            "containers",
            only(|stock, full| stock.containers = full.containers),
        ),
        ("images", only(|stock, full| stock.images = full.images)),
        ("volumes", only(|stock, full| stock.volumes = full.volumes)),
        (
            "networks",
            only(|stock, full| stock.networks = full.networks),
        ),
    ];
    for (kind, stock) in cases {
        let engine = stock.serve();
        let reason = explain_refusal(&mark(&engine));
        assert!(
            reason.contains(&format!("holds {kind}")),
            "{kind}: {reason}"
        );
        assert_eq!(engine.list_changes(), [""; 0]);
    }
}

#[test]
fn a_step_that_an_engine_refuses_fails_the_test_at_its_end_with_the_reason() {
    let engine = FakeEngine::start("1.57");
    let engine = open_throwaway_engine(&mark(&engine)).ok().unwrap();
    let mut unable = Unable::new(&engine);
    assert_eq!(unable.note("do this", Ok(1)), Some(1));
    let refused: Result<u8, String> = Err("500 not here".into());
    assert_eq!(unable.note("do that", refused), None);
    let failed = catch_unwind(|| unable.fail_when_a_step_is_missing());
    let message = failed.unwrap_err();
    let message = message.downcast_ref::<String>().unwrap();
    let expected = "Docker with API 1.57 could not do that: 500 not here";
    assert!(message.contains(expected), "{message}");
}
