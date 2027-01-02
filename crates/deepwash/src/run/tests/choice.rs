use std::collections::HashSet;
use std::time::{Duration, Instant};

use deepwash_core::model::{Filters, Item, Risk, State, Weight, WhyNotTicked};

use super::fixtures::describe_item;
use crate::cli::ItemChoice;
use crate::run::Findings;
use crate::run::choice::{choose, note_what_stays};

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
            item.state = State::Skipped(format!("reason {index}").into());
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
fn a_refused_object_keeps_its_name_beside_its_identifier() {
    let mut item = describe_item("container:4f3a@docker");
    item.label = "web-server".into();
    item.state = State::Skipped("it runs".into());
    let mut findings = Findings::default();
    findings.plan.items.push(item);
    let choice = ItemChoice {
        select: vec!["container:4f3a@docker".into()],
        ..ItemChoice::default()
    };
    choose(&mut findings, &choice, Filters::default(), false).unwrap();
    let [refused] = findings.refused_choices.as_slice() else {
        panic!("{:?}", findings.refused_choices);
    };
    assert_eq!(refused.reason, "web-server cannot be selected: it runs");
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

#[test]
fn everything_but_what_is_excluded_is_ticked_and_what_cannot_be_is_reported() {
    let mut findings = Findings::default();
    let mut unavailable = describe_item("unavailable");
    unavailable.state = State::Skipped("it is a doubt".into());
    let twins = [describe_item("twin"), describe_item("twin")];
    let mut blocked = describe_item("blocked");
    blocked.blocked_by = vec!["excluded".into()];
    let others = ["excluded", "unticked"].map(|name| Item {
        risk: Risk::Data,
        preselected: false,
        ..describe_item(name)
    });
    findings.plan.items = [vec![unavailable, blocked], others.into(), twins.into()].concat();
    let choice = ItemChoice {
        exclude: vec!["excluded".into()],
        ..ItemChoice::default()
    };
    choose(&mut findings, &choice, Filters::default(), true).unwrap();
    let ticked: Vec<&str> = findings
        .iterate_ticked()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(ticked, ["unticked"]);
    let refused = findings.refused_choices.iter();
    let refused: HashSet<&str> = refused.map(|choice| choice.id.as_str()).collect();
    assert_eq!(refused, HashSet::from(["twin"]));
}

#[test]
fn what_the_person_excluded_says_so_before_any_other_reason() {
    let mut item = describe_item("app");
    let serious = WhyNotTicked::new("it may exist nowhere else", Weight::OnlyCopy);
    item.reasons_not_ticked.push(serious);
    let mut findings = Findings::default();
    findings.plan.items.push(item);
    let choice = ItemChoice {
        exclude: vec!["app".into()],
        ..ItemChoice::default()
    };
    choose(&mut findings, &choice, Filters::default(), false).unwrap();
    note_what_stays(&mut findings);
    let mut reasons = findings.plan.items[0].list_reasons_not_ticked();
    assert_eq!(reasons.next(), Some("excluded by --exclude"));
    assert_eq!(reasons.last(), Some("it may exist nowhere else"));
}
