use crate::exec::EngineError;
use crate::exec::engine::ObjectError;
use crate::exec::engine::object_error::WhatIsLeft;
use crate::safety::Refusal;

const STILL_THERE: &str = "but the image itself is still there";
const NOT_KNOWN: &str = "it is not known whether the image itself is still there";

fn list_names(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

fn stop_at_the_third_name(cause: ObjectError) -> String {
    let error = ObjectError::PartlyRemoved {
        removed: list_names(&["app:1", "app:2\u{1b}"]),
        reference: "app:3".into(),
        cause: Box::new(cause),
    };
    error.to_string()
}

#[test]
fn an_image_that_was_kept_is_named_with_what_it_lost() {
    let error = ObjectError::OnlyNamesRemoved {
        removed: list_names(&["app:1", "app:2"]),
        what_is_left: WhatIsLeft::TheImage,
    };
    let message = error.to_string();
    assert!(message.starts_with("the names 'app:1', 'app:2' of the image were removed"));
    assert!(message.contains(STILL_THERE), "{message}");
    assert!(message.contains("may have another name"), "{message}");
}

#[test]
fn an_image_without_a_shown_name_is_never_said_to_have_lost_one() {
    let error = ObjectError::OnlyNamesRemoved {
        removed: Vec::new(),
        what_is_left: WhatIsLeft::TheImage,
    };
    let message = error.to_string();
    assert!(message.starts_with("the image may only"), "{message}");
    assert!(message.contains(STILL_THERE), "{message}");
    assert!(!message.contains("''"), "{message}");
}

#[test]
fn a_removal_that_stopped_says_whether_the_image_is_still_there() {
    let busy = EngineError::Busy {
        message: "made up".into(),
    };
    let message = stop_at_the_third_name(busy.into());
    assert!(message.contains("'app:1', 'app:2\u{fffd}'"), "{message}");
    assert!(message.contains(STILL_THERE), "{message}");
    assert!(message.contains("'app:3'"), "{message}");
    for uncertain in [
        EngineError::OutcomeUnknown {
            cause: Box::new(EngineError::NotFound),
        }
        .into(),
        Refusal::EngineObjectGone {
            label: "app:3".into(),
        }
        .into(),
    ] {
        let message = stop_at_the_third_name(uncertain);
        assert!(message.contains(NOT_KNOWN), "{message}");
        assert!(!message.contains(STILL_THERE), "{message}");
    }
}
