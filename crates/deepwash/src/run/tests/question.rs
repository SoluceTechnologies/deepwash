use deepwash_core::model::{Item, Plan, Risk, Selection, Size};
use deepwash_core::providers::docker::EngineKind;

use super::fixtures::{describe_engine, describe_item};
use crate::out::text::Painter;
use crate::run::question::{is_yes, write_question};
use crate::run::{Agreement, EngineSummary, Findings};

#[test]
fn the_name_of_an_engine_is_accepted_as_it_is_or_as_it_is_shown() {
    let engine = EngineSummary {
        name: "my\u{1b}engine".into(),
        ..describe_engine(EngineKind::Docker, "unix:///run/docker.sock")
    };
    let shown = engine.write_name();
    let agreement = Agreement::NameOfEngine(engine);
    assert!(!shown.contains('\u{1b}'));
    for answer in ["my\u{1b}engine\n", &shown, &format!(" {shown}\r\n")] {
        assert!(agreement.is_reached_by(answer), "{answer:?}");
    }
    for answer in ["", "\n", "y", "yes", "MY", "default", "my"] {
        assert!(!agreement.is_reached_by(answer), "{answer:?}");
    }
}

#[test]
fn only_y_and_yes_mean_yes() {
    for answer in ["y", "Y\n", "yes\r\n", "  YES "] {
        assert!(is_yes(answer), "{answer:?}");
    }
    for answer in ["", "\n", "n", "ye", "yess", "y y", "oui", "1", "\0y"] {
        assert!(!is_yes(answer), "{answer:?}");
    }
}

#[test]
fn the_question_counts_what_is_ticked_and_names_what_is_unique() {
    let data = Item {
        risk: Risk::Data,
        size: Size::AtLeast(1_000),
        ..describe_item("data")
    };
    let unticked = Item {
        preselected: false,
        ..describe_item("unticked")
    };
    let plan = Plan {
        items: vec![describe_item("safe"), data, unticked],
        ..Plan::default()
    };
    let mut selection = Selection::preselected(&plan);
    let ask = |selection: &Selection| {
        let findings = Findings {
            plan: plan.clone(),
            selection: selection.clone(),
            ..Findings::default()
        };
        write_question(&findings, &Agreement::YesOrNo, None, Painter::plain())
    };
    assert_eq!(ask(&selection), "Permanently remove 1 item (10 B)? [y/N] ");
    let refused = selection.tick_what_may_go(&plan, &["data".into()]);
    assert!(refused.is_empty(), "{refused:?}");
    let question = ask(&selection);
    assert!(question.contains("1 item may hold something that exists nowhere else"));
    assert!(
        question.contains("Permanently remove 2 items (at least 1 KB)"),
        "{question}"
    );
}
