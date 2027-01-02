use std::cmp::Reverse;
use std::path::Path;
use std::sync::Arc;

use deepwash_core::model::{Selection, Tool};
use deepwash_core::providers::analyze::{Marked, plan_removal};

use super::App;
use crate::out::way_out::WayOut;
use crate::run::{Findings, RefusedChoice};
use crate::tui::message::Stage;
use crate::tui::removal::Removal;
use crate::tui::text;

impl App {
    pub(super) fn review_marks(&mut self) {
        let explorer = &self.explorer;
        if let Some(reason) = &explorer.why_nothing_may_go {
            return self.tell(text::say_nothing_may_go(reason));
        }
        if explorer.marks.is_waiting() {
            return self.tell(text::WAIT_FOR_THE_CHECK.into());
        }
        let marked = explorer.marks.list();
        if marked.is_empty() {
            return self.tell(
                WayOut::ToTheTrash
                    .say_that_there_is_nothing_to_review()
                    .into(),
            );
        }
        let findings = choose_marked(&explorer.root, &marked);
        if let Some(refused) = findings.refused_choices.first() {
            let id = self.shorten_home(&refused.id);
            return self.warn(text::say_not_selected(&id, &refused.reason));
        }
        let painter = self.theme.symbols.choose_painter();
        let findings = Arc::new(findings);
        let holds_a_repository = self.explorer.marks.hold_a_repository();
        let mut removal = Removal::review(Tool::Analyze, findings, marked.into(), painter);
        let along = holds_a_repository.then(|| text::WHAT_A_REPOSITORY_TAKES_ALONG.to_string());
        removal.warnings.extend(along);
        self.removal = Some(removal);
        self.go_to_stage(Stage::Review);
    }
}

fn choose_marked(root: &Path, marked: &[Marked]) -> Findings {
    let mut plan = plan_removal(root, marked);
    plan.items
        .sort_by_key(|item| Reverse(item.size.known_bytes()));
    let mut selection = Selection::preselected(&plan);
    let ids: Vec<String> = plan.items.iter().map(|item| item.id.clone()).collect();
    let refused = selection.tick_what_may_go(&plan, &ids).into_iter();
    let refused = refused.map(|(id, error)| RefusedChoice {
        reason: error.explain(&id),
        id,
    });
    Findings {
        refused_choices: refused.collect(),
        plan,
        selection,
        ..Findings::default()
    }
}
