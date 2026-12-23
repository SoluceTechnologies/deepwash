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
