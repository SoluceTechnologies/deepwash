use super::fixtures::{Applied, Workshop};
use crate::journal::Outcome;
use crate::model::Selection;

fn tick(workshop: &Workshop, id: &str) -> Selection {
    let mut selection = Selection::default();
    selection.toggle(&workshop.plan, id).unwrap();
    selection
}

fn apply(workshop: &Workshop, selection: &Selection) -> Applied {
    workshop.apply_selection(selection, None, |_| {})
}

#[test]
fn an_unticked_item_with_the_id_of_a_ticked_one_stays_and_so_does_the_ticked_one() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let selection = tick(&workshop, "app");
    let other = workshop.home.create_file("projects/other/target/file");
    workshop.add_folder("app", other.parent().unwrap());

    let applied = apply(&workshop, &selection);

    assert!(other.exists());
    assert!(workshop.target("app").join("debug/app").exists());
    assert!(applied.explain_skip("app").contains("several items"));
    assert_eq!((applied.report.removed, applied.report.skipped), (0, 1));
    assert!(applied.list_started().is_empty());
}

#[test]
fn an_item_that_took_the_id_of_the_ticked_one_stays() {
    let mut workshop = Workshop::with_projects(&["app", "ticked too"]);
    let mut selection = tick(&workshop, "app");
    selection.toggle(&workshop.plan, "ticked too").unwrap();
    let other = workshop.home.create_file("projects/other/target/file");
    workshop.plan.items.remove(0);
    workshop.add_folder("app", other.parent().unwrap());

    let applied = apply(&workshop, &selection);

    assert!(other.exists());
    assert!(
        applied
            .explain_skip("app")
            .contains("not what was selected")
    );
    assert_eq!(*applied.outcome("ticked too"), Outcome::Removed);
}

#[test]
fn a_ticked_item_that_left_the_plan_is_reported() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let selection = tick(&workshop, "app");
    workshop.plan.items.clear();

    let applied = apply(&workshop, &selection);

    assert!(
        applied
            .explain_skip("app")
            .contains("no longer in the list")
    );
    assert!(workshop.target("app").exists());
}
