use std::collections::HashMap;

use super::fake_engine::{FakeEngine, PANICKING, describe_object};
use super::fixtures::Workshop;
use crate::exec::EngineError;
use crate::journal::history;
use crate::model::{DockerKind, Size};

const NAME: &str = "sha256:2";

fn cut_the_answer() -> EngineError {
    EngineError::OutcomeUnknown {
        cause: Box::new(EngineError::NotFound),
    }
}

fn fail_meanwhile() -> EngineError {
    EngineError::FailedMeanwhile {
        message: "made up".into(),
    }
}

fn assert_freed(kind: DockerKind, name: &str, engine: &FakeEngine, expected: Size) {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_object(kind, name, &[]));
    let applied = workshop.apply_with_engine(engine);
    assert_eq!(applied.report.failed, 1);
    assert_eq!(applied.outcomes[name].1, expected, "{kind:?}");
    assert_eq!(applied.report.freed, Size::Exact(0) + expected, "{kind:?}");
    let runs = history(&workshop.home.dirs).unwrap().runs;
    assert_eq!(runs[0].items[0].freed, expected, "{kind:?}");
}

#[test]
fn a_removal_that_may_have_happened_never_says_that_nothing_was_freed() {
    for kind in [
        DockerKind::Container,
        DockerKind::Image,
        DockerKind::Network,
        DockerKind::Volume,
        DockerKind::BuildCache,
    ] {
        for failure in [cut_the_answer(), fail_meanwhile()] {
            let engine = FakeEngine {
                failures: HashMap::from([
                    (NAME.into(), failure.clone()),
                    ("every unused record".into(), failure),
                ]),
                ..FakeEngine::default()
            };
            assert_freed(kind, NAME, &engine, Size::Unknown);
        }
    }
}

#[test]
fn a_removal_that_the_engine_refused_freed_nothing() {
    let engine = FakeEngine {
        refused: vec![NAME.into()],
        ..FakeEngine::default()
    };
    for kind in [DockerKind::Container, DockerKind::Image, DockerKind::Volume] {
        assert_freed(kind, NAME, &engine, Size::Exact(0));
    }
}

#[test]
fn what_an_image_without_its_names_freed_is_not_known() {
    let engine = FakeEngine {
        keeps_untagged_images: true,
        ..FakeEngine::default()
    };
    assert_freed(DockerKind::Image, NAME, &engine, Size::Unknown);
}

#[test]
fn what_an_item_freed_before_a_panic_is_not_known() {
    let engine = FakeEngine::default();
    assert_freed(DockerKind::Network, PANICKING, &engine, Size::Unknown);
}
