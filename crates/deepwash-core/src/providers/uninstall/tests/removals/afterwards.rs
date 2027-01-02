use super::fixtures::{APT, Removals};
use crate::journal::Outcome;
use crate::model::Size;

const REMOVES_ONE_MORE: &str = "echo \"$name\" >> order
    /bin/grep -v '^other:i386 ' installed > left; /bin/mv left installed";

fn prepare(removal: &str) -> Removals {
    let mut removals = Removals::with_apt();
    removals
        .install("draw", "")
        .install("other:i386", "library");
    removals.install("other", "library");
    removals.workshop.plan = removals.scan();
    let script = APT.replace("echo \"$name\" >> order", removal);
    removals.system.add_system_program("apt-get", &script);
    removals
}

#[test]
fn what_went_without_being_shown_is_named_with_the_way_back() {
    let mut removals = prepare(REMOVES_ONE_MORE);
    let applied = removals.apply_plan(&["draw"]);
    let id = removals.identify("draw");
    let why = applied.explain_failure(&id);
    for part in [
        "apt-get also removed other:i386, which was not shown",
        "type: sudo apt-get install other:i386",
    ] {
        assert!(why.contains(part), "{why}");
    }
    assert_eq!(applied.outcomes[&id].1, Size::Unknown);
}

#[test]
fn a_failed_removal_names_what_went_all_the_same() {
    let failing = format!("{REMOVES_ONE_MORE}; echo 'E: broken' >&2; exit 100");
    let mut removals = prepare(&failing);
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_failure(&removals.identify("draw"));
    assert!(why.contains("other:i386") && why.contains("code 100"));
}

#[test]
fn a_question_afterwards_without_an_answer_is_told() {
    let mut removals = prepare("echo \"$name\" >> order");
    removals.system.add_system_program(
        "dpkg-query",
        "[ -e order ] && { echo 'the database is locked' >&2; exit 2; }
        while read -r name rest; do printf 'installed\\t%s\\n' \"$name\"; done < installed",
    );
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_failure(&removals.identify("draw"));
    assert!(why.contains("what went is not known"), "{why}");
    assert!(why.contains("the database is locked"), "{why}");
}

#[test]
fn nothing_starts_when_what_is_installed_cannot_be_listed_before() {
    let mut removals = prepare("echo \"$name\" >> order");
    removals.system.add_system_program("dpkg-query", "exit 2");
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_skip(&removals.identify("draw"));
    assert!(why.contains("nothing was removed"), "{why}");
    assert_eq!(removals.count_runs(), 0);
}

#[test]
fn a_removal_of_what_was_shown_is_an_ordinary_one() {
    let mut removals = prepare("echo \"$name\" >> order");
    let applied = removals.apply_plan(&["draw"]);
    let id = removals.identify("draw");
    assert_eq!(*applied.outcome(&id), Outcome::Removed);
}
