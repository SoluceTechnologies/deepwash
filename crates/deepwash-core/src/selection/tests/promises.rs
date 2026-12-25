use super::fixtures::*;
use crate::model::{Plan, Risk, Selection, State, Ticks};

fn list_ids<'plan>(selection: &Selection, plan: &'plan Plan) -> Vec<&'plan str> {
    let ticks = Ticks::read(plan, selection);
    let items = ticks.list_what_could_be_ticked(plan, selection);
    items.into_iter().map(|item| item.id.as_str()).collect()
}

fn nest() -> Plan {
    build_plan([
        build_folder(&["app", "target"], 100),
        build_folder(&["app", "target", "gen"], 40),
        build_folder(&["app", "target", "gen", "deep"], 7),
        build_folder(&["other"], 3),
    ])
}

#[test]
fn everything_that_a_person_could_tick_is_promised() {
    let mut plan = nest();
    plan.items[1].risk = Risk::Data;
    plan.items.push(build_item("blocker"));
    plan.items.push(build_blocked_item("blocked", "blocker"));
    let selection = Selection::default();
    let all: Vec<&str> = plan.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(list_ids(&selection, &plan), all);
    assert_eq!(list_ticked_ids(&selection), [""; 0]);
}

#[test]
fn what_holds_something_that_stays_is_never_promised() {
    for state in [State::Protected("kept".into()), State::Skipped("no".into())] {
        let mut plan = nest();
        plan.items[1].state = state;
        let promised = list_ids(&Selection::default(), &plan);
        assert_eq!(promised, ["app>target>gen>deep", "other"]);
    }
    let mut plan = nest();
    let hidden = plan.items.remove(1);
    plan.hidden.push(hidden);
    let promised = list_ids(&Selection::default(), &plan);
    assert_eq!(promised, ["app>target>gen>deep", "other"]);
}

#[test]
fn nothing_around_or_inside_an_excluded_folder_is_promised() {
    let plan = nest();
    let mut selection = Selection::default();
    let excluded = to_ids(&["app>target>gen"]);
    selection.apply_flags(&plan, &[], &excluded).unwrap();
    assert_eq!(list_ids(&selection, &plan), ["other"]);
}

#[test]
fn what_waits_for_something_that_stays_is_never_promised() {
    let selection = Selection::default();
    let never = build_never_tickable_plan();
    assert_eq!(list_ids(&selection, &never), [""; 0]);
    let mut plan = build_plan([
        build_item("blocker"),
        build_blocked_item("blocked", "blocker"),
    ]);
    plan.items[0].state = State::Protected("it is running".into());
    assert_eq!(list_ids(&selection, &plan), [""; 0]);
}
