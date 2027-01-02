use std::env;
use std::path::Path;
use std::time::Instant;

use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, Plan, State};

use super::removal::{Computer, describe};
use super::throwaway::{LAST_LINE, Role, find_role};

const ENDS: &str = "DEEPWASH_REAL_REMOVAL_ENDS";
const LEFTOVERS_THAT_WERE_PLANTED: usize = 3;
const SAYS: &str = "DEEPWASH_REAL_REMOVAL_SAYS";

#[test]
fn a_real_application_ends_as_this_machine_expects() {
    let Some(role) = find_role() else {
        return;
    };
    let ends = env::var(ENDS).unwrap();
    let says = env::var(SAYS).unwrap_or_default();
    let computer = Computer::open();
    println!("step 1: list what is installed");
    let plan = computer.scan();
    println!("step 1 found {} items", plan.items.len());
    let item = find(&plan, &role.application);
    println!("{}", describe(item));
    assert!(!item.preselected);
    println!("step 2: '{ends}' is expected");
    let (reason, must_be_gone) = match ends.as_str() {
        "refused" => match &item.state {
            State::Skipped(reason) | State::Protected(reason) => (reason.text.clone(), false),
            State::Available => panic!("it could be removed"),
        },
        "removed" | "trashed" | "stays" => remove(&computer, &plan, item, &ends),
        other => panic!("{ENDS} does not know '{other}'"),
    };
    println!("says: {reason}");
    assert!(reason.contains(&says), "'{says}' is not in '{reason}'");
    println!("step 3: list what is installed again");
    check_what_is_left(&computer.scan(), &role, must_be_gone);
    println!("\n{LAST_LINE}");
}

fn remove(computer: &Computer, plan: &Plan, item: &Item, ends: &str) -> (String, bool) {
    assert_eq!(item.state, State::Available);
    let beginning = Instant::now();
    let mut chosen = vec![item.id.clone()];
    if ends == "trashed" {
        let leftovers = plan.items.iter();
        let leftovers = leftovers.filter(|one| one.blocked_by == [item.id.clone()]);
        chosen.extend(leftovers.map(|one| one.id.clone()));
        assert_eq!(chosen.len(), 1 + LEFTOVERS_THAT_WERE_PLANTED, "{chosen:?}");
    }
    let mut outcomes = computer.remove(plan, &chosen);
    println!("{outcomes:?} after {:?}", beginning.elapsed());
    let outcome = outcomes.remove(0);
    for (outcome, id) in outcomes.iter().zip(&chosen[1..]) {
        assert_eq!(*outcome, Outcome::Trashed, "{id}");
        assert!(Path::new(id).symlink_metadata().is_err(), "{id}");
    }
    match (ends, outcome) {
        ("removed", Outcome::Removed) | ("trashed", Outcome::Trashed) => (String::new(), true),
        ("stays", Outcome::Skipped(reason)) => (reason, false),
        (_, other) => panic!("it ended as {other:?}"),
    }
}

fn check_what_is_left(plan: &Plan, role: &Role, must_be_gone: bool) {
    let is_listed = |id: &str| plan.items.iter().any(|item| item.id == id);
    assert_eq!(is_listed(&role.application), !must_be_gone);
    for neighbour in &role.stays {
        find(plan, neighbour);
    }
}

fn find<'a>(plan: &'a Plan, id: &str) -> &'a Item {
    let item = plan.items.iter().find(|item| item.id == id);
    item.unwrap_or_else(|| {
        let ids: Vec<&str> = plan.items.iter().map(|item| item.id.as_str()).collect();
        panic!("no {id} in {ids:#?}: {:?}", plan.notes)
    })
}
