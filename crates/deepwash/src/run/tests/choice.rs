use std::time::{Duration, Instant};

use deepwash_core::model::{Filters, Risk, State};

use super::fixtures::describe_item;
use crate::cli::ItemChoice;
use crate::run::Findings;
use crate::run::choice::choose;

const LIMIT: Duration = Duration::from_secs(10);

fn list_names() -> Vec<String> {
    (0..3_000).map(|index| format!("item-{index}")).collect()
}

fn choose_all(refuse: impl Fn(usize) -> bool) -> Findings {
    let mut findings = Findings::default();
    for (index, name) in list_names().iter().enumerate() {
        let mut item = describe_item(name);
        item.risk = Risk::Data;
        item.preselected = false;
        if refuse(index) {
            item.state = State::Skipped(format!("reason {index}"));
        }
        findings.plan.items.push(item);
    }
    let choice = ItemChoice {
        select: list_names(),
        ..ItemChoice::default()
    };
    let started = Instant::now();
    choose(&mut findings, &choice, Filters::default(), false).unwrap();
    assert!(started.elapsed() < LIMIT, "{:?}", started.elapsed());
    findings
}

#[test]
fn one_refused_name_among_thousands_costs_nothing_to_the_others() {
    let findings = choose_all(|index| index == 1_500);
    assert_eq!(findings.count_ticked(), 2_999);
    let [refused] = findings.refused_choices.as_slice() else {
        panic!("{:?}", findings.refused_choices);
    };
    assert_eq!(refused.id, "item-1500");
    assert!(refused.reason.contains("reason 1500"), "{}", refused.reason);
}

#[test]
fn thousands_of_refused_names_keep_their_own_reason() {
    let findings = choose_all(|_| true);
    assert_eq!(findings.count_ticked(), 0);
    assert_eq!(findings.refused_choices.len(), 3_000);
    for (index, refused) in findings.refused_choices.iter().enumerate() {
        assert!(refused.reason.ends_with(&format!("reason {index}")));
    }
}
