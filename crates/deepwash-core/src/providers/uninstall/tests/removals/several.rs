use std::slice::from_ref;

use super::fixtures::Removals;
use crate::journal::Outcome;
use crate::model::{Selection, Ticks};

#[test]
fn two_applications_go_one_after_the_other_and_the_second_is_simulated_again() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("paint", "");
    removals.workshop.plan = removals.scan();
    std::fs::write(removals.system.root.join("asked"), "").unwrap();
    let applied = removals.apply_plan(&["draw", "paint"]);
    assert_eq!(applied.report.removed, 2, "{:?}", applied.outcomes);
    let asked = removals.system.read("asked");
    let asked: Vec<(bool, &str)> = asked
        .lines()
        .map(|line| {
            let name = line.rsplit(' ').next().unwrap();
            (line.contains("--simulate"), name)
        })
        .collect();
    let expected = [
        (true, "draw:native"),
        (true, "draw:native"),
        (false, "draw:native"),
        (true, "paint:native"),
        (true, "paint:native"),
        (false, "paint:native"),
    ];
    assert_eq!(asked, expected);
}

#[test]
fn two_applications_that_share_a_package_go_in_one_run() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("paint", "");
    removals.install("both", "library");
    removals.needs("both", "draw").needs("both", "paint");
    let applied = removals.apply(&["draw", "paint"]);
    for name in ["draw", "paint"] {
        let id = removals.identify(name);
        assert_eq!(*applied.outcome(&id), Outcome::Removed, "{name}");
    }
    assert_eq!(removals.system.read("installed"), "");
}

#[test]
fn a_shorter_answer_about_what_is_still_installed_is_refused() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("tool", "library");
    removals.needs("tool", "draw");
    removals.workshop.plan = removals.scan();
    std::fs::write(removals.system.root.join("goes/draw"), "draw 1.0\n").unwrap();
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_skip(&removals.identify("draw"));
    assert!(why.contains("no longer the ones"), "{why}");
    assert_eq!(removals.count_runs(), 0);
}

#[test]
fn an_application_that_went_with_another_one_is_already_gone() {
    let mut removals = Removals::with_apt();
    removals.install("mail", "").install("server", "");
    removals.needs("server", "mail");
    let applied = removals.apply(&["mail", "server"]);
    let why = applied.explain_skip(&removals.identify("server"));
    assert_eq!(why, "it is already gone with 'mail'");
    assert_eq!(removals.system.read("order"), "mail\n");
}

#[test]
fn an_excluded_application_is_not_taken_by_another_one() {
    let mut removals = Removals::with_apt();
    removals.install("mail", "").install("server", "");
    removals.needs("mail", "server");
    removals.workshop.plan = removals.scan();
    let (mail, server) = (removals.identify("mail"), removals.identify("server"));
    let plan = removals.workshop.plan.clone();
    let mut selection = Selection::default();
    let refused = selection.apply_flags(&plan, from_ref(&server), from_ref(&mail));
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("mail") && refused.contains("excluded"));

    let mut selection = removals.select(&["server"]);
    let position = |id: &str| plan.items.iter().position(|item| item.id == id).unwrap();
    let mut ticks = Ticks::read(&plan, &selection);
    ticks.exclude(&plan, &mut selection, position(&mail));
    assert!(!ticks.holds(position(&server)));
    let reasons = selection.explain_what_stays(&plan);
    assert!(reasons[&server].contains("excluded"), "{reasons:?}");
}
