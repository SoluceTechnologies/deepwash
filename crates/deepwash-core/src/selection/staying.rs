use super::SelectionError;
use crate::model::{Item, Target};
use crate::sanitize::clean_text;

#[derive(Clone, Copy)]
pub(super) struct StaysInside<'plan> {
    held: &'plan Item,
    why_it_may_not_go_along: Option<&'static str>,
}

impl<'plan> StaysInside<'plan> {
    pub(super) fn find(holder: &Item, held: &'plan Item, is_ticked: bool) -> Option<Self> {
        let why_it_may_not_go_along = compare_methods(holder, held);
        let goes_along = is_ticked && why_it_may_not_go_along.is_none();
        (!goes_along).then_some(Self {
            held,
            why_it_may_not_go_along,
        })
    }

    pub(super) fn refuse(self, label: String) -> SelectionError {
        let inner = clean_text(self.held.id.as_ref());
        match self.why_it_may_not_go_along {
            Some(reason) => SelectionError::HoldsAnotherMethod {
                label,
                inner,
                reason,
            },
            None => SelectionError::HoldsUnticked { label, inner },
        }
    }

    pub(super) fn explain(self) -> String {
        let held = clean_text(self.held.id.as_ref());
        let reason = self.why_it_may_not_go_along;
        let reason = reason.unwrap_or("which is not selected");
        format!("removing it would also remove '{held}', {reason}")
    }
}

fn compare_methods(holder: &Item, held: &Item) -> Option<&'static str> {
    match (&holder.target, &held.target) {
        (
            Target::Path { path, method, .. },
            Target::Path {
                path: held_path,
                method: held_method,
                ..
            },
        ) => method.explain_why_it_may_not_take(*held_method, path == held_path),
        (Target::Docker { .. } | Target::Owner { .. }, _)
        | (_, Target::Docker { .. } | Target::Owner { .. }) => None,
    }
}
