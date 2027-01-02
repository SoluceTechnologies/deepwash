use super::fixtures::*;
use crate::model::Method::{self, Delete, EmptyContents, Trash};
use crate::model::{Item, Plan, Selection, SelectionError, Target, Ticks};

const OUTER: [&str; 2] = ["app", "target"];
const INNER: [&str; 3] = ["app", "target", "gen"];

fn build(names: &[&str], id: &str, chosen: Method) -> Item {
    let mut item = build_folder(names, 10);
    item.id = id.into();
    if let Target::Path { method, .. } = &mut item.target {
        *method = chosen;
    }
    item
}

fn nest(holder: Method, place: &[&str], held: Method) -> Plan {
    build_plan([build(&OUTER, "holder", holder), build(place, "held", held)])
}

fn refuse_holder(plan: &Plan) -> SelectionError {
    let mut selection = Selection::preselected(plan);
    assert!(!selection.holds(&plan.items[0]));
    let why = selection.explain_what_stays(plan);
    let refusal = selection.toggle(plan, "holder").unwrap_err();
    let ticks = Ticks::read(plan, &selection);
    let quick = ticks.explain_refusal(plan, &selection, 0);
    assert_eq!(quick, Some(refusal.clone()));
    let could_be_ticked = ticks.list_what_could_be_ticked(plan, &selection);
    assert!(could_be_ticked.iter().all(|item| item.id != "holder"));
    assert!(refusal.to_string().ends_with(&why["holder"]), "{refusal}");
    refusal
}

#[test]
fn an_item_that_holds_one_with_another_method_is_never_ticked_or_promised() {
    for (holder, held, reason) in [
        (Delete, Trash, "which must go to the Trash"),
        (EmptyContents, Trash, "which must go to the Trash"),
        (Delete, EmptyContents, "a folder that must stay"),
        (EmptyContents, EmptyContents, "a folder that must stay"),
        (Trash, EmptyContents, "a folder that must stay"),
    ] {
        let plan = nest(holder, &INNER, held);
        let expected =
            format!("target cannot be selected: removing it would also remove 'held', {reason}");
        assert_eq!(refuse_holder(&plan).to_string(), expected);
        assert_eq!(list_ticked_ids(&Selection::preselected(&plan)), ["held"]);
    }
}

#[test]
fn two_methods_at_one_place_keep_each_other() {
    for (one, other) in [
        (Delete, Trash),
        (Delete, EmptyContents),
        (EmptyContents, Trash),
    ] {
        for (holder, held) in [(one, other), (other, one)] {
            let plan = nest(holder, &OUTER, held);
            refuse_holder(&plan);
            assert!(list_ticked_ids(&Selection::preselected(&plan)).is_empty());
        }
    }
}

#[test]
fn what_goes_to_the_trash_takes_what_it_holds_and_the_same_method_twice_is_one() {
    for held in [Delete, Trash] {
        let selection = Selection::preselected(&nest(Trash, &INNER, held));
        assert_eq!(list_ticked_ids(&selection), ["held", "holder"]);
    }
    for method in [Delete, EmptyContents, Trash] {
        let selection = Selection::preselected(&nest(method, &OUTER, method));
        assert_eq!(list_ticked_ids(&selection), ["held", "holder"]);
    }
    let emptied = Selection::preselected(&nest(EmptyContents, &INNER, Delete));
    assert_eq!(list_ticked_ids(&emptied), ["held", "holder"]);
}
