use deepwash_core::model::Risk;

use super::Findings;
use crate::out::words::{say_count, say_size};

pub fn write_question(findings: &Findings, journal_problem: Option<&str>) -> String {
    let ticked = findings.count_ticked();
    let size = say_size(findings.selection.total(&findings.plan));
    let mut question = String::new();
    if let Some(problem) = journal_problem {
        question.push_str(&format!(
            "What is removed will not be written down: {problem}.\n"
        ));
    }
    let items = findings.plan.items.iter();
    let unique = items
        .filter(|item| findings.selection.holds(item) && item.risk == Risk::Data)
        .count();
    if unique > 0 {
        let items = say_count(unique, "item");
        question.push_str(&format!(
            "{items} may hold something that exists nowhere else.\n"
        ));
    }
    let items = say_count(ticked, "item");
    question.push_str(&format!("Remove {items} ({size}) for good? [y/N] "));
    question
}

pub fn is_yes(answer: &str) -> bool {
    let answer = answer.trim();
    ["y", "yes"]
        .iter()
        .any(|yes| answer.eq_ignore_ascii_case(yes))
}
