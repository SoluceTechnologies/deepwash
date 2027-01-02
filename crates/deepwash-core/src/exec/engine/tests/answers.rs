use super::fixtures::{list_removals, refuse_with, start_connected};
use crate::exec::EngineError;
use crate::providers::docker::Engine;
use crate::providers::docker::tests::fake_engine::{FakeEngine, Reply};
use crate::providers::docker::tests::fixtures::{SHORT, connect, connect_with_limit_for_removals};

fn connect_for(server: &FakeEngine, reply: &Reply) -> Engine {
    match reply {
        Reply::Never | Reply::StopsAfterHeaders => connect_with_limit_for_removals(server, SHORT),
        _ => connect(server).unwrap(),
    }
}

fn list_failures(reply: &Reply) -> Vec<(&'static str, EngineError)> {
    let list_one = |removal: super::fixtures::Removal| {
        let server = FakeEngine::start("1.57");
        let engine = connect_for(&server, reply);
        server.reply(removal.route, reply.clone());
        (removal.route, (removal.run)(&engine).unwrap_err())
    };
    list_removals().into_iter().map(list_one).collect()
}

#[test]
fn what_is_already_gone_was_not_found() {
    for (route, error) in list_failures(&refuse_with(404)) {
        assert_eq!(error, EngineError::NotFound, "{route}");
    }
}

#[test]
fn a_conflict_means_that_the_engine_keeps_it() {
    for (route, error) in list_failures(&refuse_with(409)) {
        assert!(matches!(error, EngineError::Busy { .. }), "{route}");
        let message = error.to_string();
        assert!(message.contains("a made-up\u{fffd} reason"), "{message}");
    }
}

#[test]
fn a_refusal_says_the_reason_of_the_engine() {
    for status in [400, 403] {
        for (route, error) in list_failures(&refuse_with(status)) {
            assert!(matches!(error, EngineError::Refused { .. }), "{route}");
            assert!(error.to_string().contains("a made-up"), "{route}");
        }
    }
}

#[test]
fn a_failure_of_the_engine_never_says_that_nothing_was_touched() {
    for status in [500, 503] {
        for (route, error) in list_failures(&refuse_with(status)) {
            let is_uncertain = matches!(error, EngineError::FailedMeanwhile { .. });
            assert!(is_uncertain, "{route}");
            assert!(error.to_string().contains("may be partly"), "{error}");
        }
    }
}

#[test]
fn a_removal_without_an_answer_is_reported_as_not_known() {
    for reply in [Reply::HangsUp, Reply::Never] {
        for (route, error) in list_failures(&reply) {
            let is_unknown = matches!(error, EngineError::OutcomeUnknown { .. });
            assert!(is_unknown, "{route}: {error}");
            let message = error.to_string();
            assert!(message.contains("is not known"), "{message}");
            let was_lost = message.contains("the connection to the container engine was lost");
            assert_eq!(was_lost, matches!(reply, Reply::HangsUp), "{message}");
        }
    }
}

#[test]
fn a_removal_is_never_sent_twice() {
    for removal in list_removals() {
        let server = FakeEngine::start("1.57");
        let engine = connect(&server).unwrap();
        server.reply(removal.route, Reply::HangsUp);
        assert!((removal.run)(&engine).is_err());
        assert_eq!(server.list_changes().len(), 1, "{}", removal.route);
    }
}

#[test]
fn an_answer_that_breaks_off_leaves_an_image_and_the_cache_unknown() {
    for reply in [
        Reply::CutInTheMiddle,
        Reply::StopsAfterHeaders,
        Reply::Text("not what was asked".into()),
    ] {
        for removal in list_removals() {
            if !removal.route.contains("images") && !removal.route.contains("prune") {
                continue;
            }
            let server = FakeEngine::start("1.57");
            let engine = connect_for(&server, &reply);
            server.reply(removal.route, reply.clone());
            let error = (removal.run)(&engine).unwrap_err();
            let is_unknown = matches!(error, EngineError::OutcomeUnknown { .. });
            assert!(is_unknown, "{}: {error}", removal.route);
        }
    }
}

#[test]
fn an_engine_that_stopped_before_the_request_touched_nothing() {
    for removal in list_removals() {
        let (mut server, engine) = start_connected("1.57");
        server.stop();
        let error = (removal.run)(&engine).unwrap_err();
        assert!(
            !matches!(error, EngineError::OutcomeUnknown { .. }),
            "{}: {error}",
            removal.route
        );
    }
}
