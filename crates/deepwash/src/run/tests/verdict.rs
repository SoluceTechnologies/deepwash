use deepwash_core::exec::Report;
use deepwash_core::model::{Plan, Selection};

use super::fixtures::describe_item;
use crate::exit::Exit;
use crate::run::verdict::judge;
use crate::run::{Findings, RefusedChoice};

fn refuse_choice() -> Vec<RefusedChoice> {
    vec![RefusedChoice {
        id: "refused".into(),
        reason: "tracked".into(),
    }]
}

fn judge_removal(removed: u32, skipped: u32, failed: u32, is_cancelled: bool) -> Exit {
    let report = Report {
        removed,
        skipped,
        failed,
        ..Report::default()
    };
    let findings = Findings {
        report: Some(report),
        ..Findings::default()
    };
    judge(&findings, is_cancelled)
}

#[test]
fn the_most_serious_outcome_of_a_removal_gives_the_code() {
    assert_eq!(judge_removal(2, 0, 0, false), Exit::Success);
    assert_eq!(judge_removal(1, 5, 0, false), Exit::Success);
    assert_eq!(judge_removal(0, 0, 0, false), Exit::Success);
    assert_eq!(judge_removal(0, 5, 0, false), Exit::Refused);
    assert_eq!(judge_removal(0, 5, 1, false), Exit::SomeFailed);
    assert_eq!(judge_removal(5, 0, 1, false), Exit::SomeFailed);
    assert_eq!(judge_removal(5, 5, 1, true), Exit::Cancelled);
}

#[test]
fn an_item_moved_to_the_trash_was_accepted() {
    let report = Report {
        trashed: 1,
        skipped: 5,
        ..Report::default()
    };
    let findings = Findings {
        report: Some(report),
        ..Findings::default()
    };
    assert_eq!(judge(&findings, false), Exit::Success);
}

#[test]
fn a_removal_that_the_history_misses_is_not_a_success() {
    let report = Report {
        removed: 1,
        journal_failure: Some("the disk is full".into()),
        ..Report::default()
    };
    let findings = Findings {
        report: Some(report),
        ..Findings::default()
    };
    assert_eq!(judge(&findings, false), Exit::SomeFailed);
}

#[test]
fn a_refused_choice_gives_the_code_only_when_nothing_else_is_ticked() {
    let alone = Findings {
        refused_choices: refuse_choice(),
        ..Findings::default()
    };
    assert_eq!(judge(&alone, false), Exit::Refused);
    let plan = Plan {
        items: vec![describe_item("ticked")],
        ..Plan::default()
    };
    let with_another = Findings {
        selection: Selection::preselected(&plan),
        plan,
        refused_choices: refuse_choice(),
        ..Findings::default()
    };
    assert_eq!(judge(&with_another, false), Exit::Success);
}
