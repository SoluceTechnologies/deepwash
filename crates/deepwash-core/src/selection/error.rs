use crate::sanitize::clean_text;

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
    #[error("{label} cannot be selected: it also changes '{inner}', which is excluded")]
    ChangesExcluded { label: String, inner: String },
    #[error("{label} cannot be selected before {}", .blockers.join(", "))]
    Blocked {
        label: String,
        blockers: Vec<String>,
    },
}

const REFUSED: &str = " cannot be selected";

impl SelectionError {
    pub fn explain(&self, id_beside_it: &str) -> String {
        let text = self.to_string();
        let label = self.find_label();
        let label = label.filter(|label| *label == clean_text(id_beside_it.as_ref()));
        let after = label.and_then(|label| text.strip_prefix(label));
        match after.and_then(|after| after.strip_prefix(REFUSED)) {
            Some(after) => match after.strip_prefix(": ") {
                Some(reason) => reason.to_string(),
                None => format!("it{REFUSED}{after}"),
            },
            None => text,
        }
    }

    fn find_label(&self) -> Option<&str> {
        match self {
            Self::UnknownId { .. } | Self::SharedId { .. } => None,
            Self::Unavailable { label, .. }
            | Self::HoldsUnticked { label, .. }
            | Self::HoldsExcluded { label, .. }
            | Self::HoldsAnotherMethod { label, .. }
            | Self::Excluded { label }
            | Self::InsideExcluded { label, .. }
            | Self::ChangesExcluded { label, .. }
            | Self::Blocked { label, .. } => Some(label),
        }
    }
}
