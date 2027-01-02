use super::fixtures::*;
use crate::model::SelectionError;

#[test]
fn each_selection_error_reads_as_a_sentence() {
    for (error, message) in [
        (
            SelectionError::UnknownId { id: "nope".into() },
            "no item with id nope",
        ),
        (
            SelectionError::SharedId { id: "twin".into() },
            "id twin is ambiguous: several items share it",
        ),
        (
            SelectionError::Unavailable {
                label: "cache".into(),
                reason: "in use".into(),
            },
            "cache cannot be selected: in use",
        ),
        (
            build_blocked_error("image", &["first", "second"]),
            "image cannot be selected before first, second",
        ),
    ] {
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn a_reason_leaves_out_the_name_only_when_the_identifier_says_it() {
    let label = || String::from("web");
    let inner = || String::from("/a/b");
    for (error, beside_its_name, beside_another_name) in [
        (
            SelectionError::UnknownId { id: "web".into() },
            "no item with id web",
            "no item with id web",
        ),
        (
            SelectionError::SharedId { id: "web".into() },
            "id web is ambiguous: several items share it",
            "id web is ambiguous: several items share it",
        ),
        (
            SelectionError::Unavailable {
                label: label(),
                reason: "in use".into(),
            },
            "in use",
            "web cannot be selected: in use",
        ),
        (
            SelectionError::HoldsUnticked {
                label: label(),
                inner: inner(),
            },
            "removing it would also remove '/a/b', which is not selected",
            "web cannot be selected: removing it would also remove '/a/b', which is not selected",
        ),
        (
            SelectionError::HoldsExcluded {
                label: label(),
                inner: inner(),
            },
            "removing it would also remove '/a/b', which is excluded",
            "web cannot be selected: removing it would also remove '/a/b', which is excluded",
        ),
        (
            SelectionError::HoldsAnotherMethod {
                label: label(),
                inner: inner(),
                reason: "which stays",
            },
            "removing it would also remove '/a/b', which stays",
            "web cannot be selected: removing it would also remove '/a/b', which stays",
        ),
        (
            SelectionError::Excluded { label: label() },
            "it is excluded",
            "web cannot be selected: it is excluded",
        ),
        (
            SelectionError::InsideExcluded {
                label: label(),
                outer: inner(),
            },
            "it is inside '/a/b', which is excluded",
            "web cannot be selected: it is inside '/a/b', which is excluded",
        ),
        (
            build_blocked_error("web", &["first", "second"]),
            "it cannot be selected before first, second",
            "web cannot be selected before first, second",
        ),
    ] {
        assert_eq!(error.explain("web"), beside_its_name);
        assert_eq!(error.explain("container:ab@c"), beside_another_name);
    }
}
