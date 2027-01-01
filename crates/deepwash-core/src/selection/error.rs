#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectionError {
    #[error("no item with id {id}")]
    UnknownId { id: String },
    #[error("id {id} is ambiguous: several items share it")]
    SharedId { id: String },
    #[error("{label} cannot be selected: {reason}")]
    Unavailable { label: String, reason: String },
    #[error(
        "{label} cannot be selected: removing it would also remove '{inner}', which is not selected"
    )]
    HoldsUnticked { label: String, inner: String },
    #[error(
        "{label} cannot be selected: removing it would also remove '{inner}', which is excluded"
    )]
    HoldsExcluded { label: String, inner: String },
    #[error("{label} cannot be selected: removing it would also remove '{inner}', {reason}")]
    HoldsAnotherMethod {
        label: String,
        inner: String,
        reason: &'static str,
    },
    #[error("{label} cannot be selected: it is excluded")]
    Excluded { label: String },
    #[error("{label} cannot be selected: it is inside '{outer}', which is excluded")]
    InsideExcluded { label: String, outer: String },
    #[error("{label} cannot be selected before {}", .blockers.join(", "))]
    Blocked {
        label: String,
        blockers: Vec<String>,
    },
}
