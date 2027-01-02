use super::fixtures::Removals;
use crate::journal::Outcome;
use crate::model::{Item, Method, Risk, Selection, Size, Ticks};
use crate::safety::tests::fixtures::with_method;

#[test]
fn every_package_that_goes_is_shown() {
    let removals = Removals::with_apt();
    removals.install("draw", "").install("draw-data", "library");
    removals.needs("draw-data", "draw");
    let item = removals.find("draw");
    let goes = item.details.iter().find(|(name, _)| name == "What goes");
    assert_eq!(goes.unwrap().1, "draw 1.0, draw-data 1.0");
    assert_eq!(
        item.target.list_packages_that_go(),
        ["draw:native", "draw-data"]
    );
    assert_eq!(item.size, Size::Estimated(2_000));
    assert!(!item.preselected);
    assert_eq!(item.risk, Risk::Costly);
    assert!(item.target.needs_a_password());
    let words = item.target.find_command_line().unwrap();
    assert!(words.ends_with(&["--".into(), "draw:native".into()]));
}

#[test]
fn an_application_goes_through_its_package_manager() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("paint", "");
    let applied = removals.apply(&["draw"]);
    let id = removals.identify("draw");
    assert_eq!(*applied.outcome(&id), Outcome::Removed);
    assert_eq!(applied.outcomes[&id].1, Size::Estimated(1_000));
    assert_eq!(
        (applied.report.trashed, applied.report.in_trash_at),
        (0, None)
    );
    assert_eq!(removals.system.read("installed"), "paint 1.0 \n");
    assert_eq!(removals.system.read("order"), "draw\n");
}

#[test]
fn another_answer_of_the_simulation_refuses_the_item() {
    for change in ["another package", "another version", "nothing left"] {
        let mut removals = Removals::with_apt();
        removals.install("draw", "").install("tool", "library");
        removals.workshop.plan = removals.scan();
        match change {
            "another package" => drop(removals.needs("tool", "draw")),
            "another version" => {
                let goes = removals.system.root.join("goes/draw");
                std::fs::write(goes, "draw 2.0\n").unwrap();
            }
            _ => std::fs::write(removals.system.root.join("installed"), "").unwrap(),
        }
        let applied = removals.apply_plan(&["draw"]);
        let id = removals.identify("draw");
        let why = applied.explain_skip(&id);
        let expected = if change == "nothing left" {
            "not installed any more"
        } else {
            "no longer the ones that were shown"
        };
        assert!(why.contains(expected), "{change}: {why}");
        assert_eq!(removals.count_runs(), 0, "{change}");
    }
}

#[test]
fn a_removal_that_takes_another_application_is_never_selected_by_all() {
    let removals = Removals::with_apt();
    removals
        .install("server", "")
        .install("mail", "")
        .install("draw", "");
    removals.needs("mail", "server");
    let plan = removals.scan();
    let item = plan.items.iter().find(|item| item.label == "server");
    let item = item.unwrap();
    assert_eq!(item.risk, Risk::Data);
    let mut reasons = item.list_reasons_not_ticked();
    assert!(reasons.any(|reason| reason == "it also uninstalls 'mail'"));
    let mut selection = Selection::preselected(&plan);
    assert!(plan.items.iter().all(|item| !selection.holds(item)));
    let mut ticks = Ticks::read(&plan, &selection);
    ticks.tick_without_data(&plan, &mut selection, 0..plan.items.len());
    let ticked = plan.items.iter().filter(|item| selection.holds(item));
    let ticked: Vec<&str> = ticked.map(|item| item.label.as_str()).collect();
    assert_eq!(ticked, ["draw", "mail"]);
}

#[test]
fn what_became_an_application_since_was_not_shown_as_one() {
    let mut removals = Removals::with_apt();
    removals.install("server", "").install("mail", "library");
    removals.needs("mail", "server");
    removals.workshop.plan = removals.scan();
    let installed = removals.system.root.join("installed");
    std::fs::write(installed, "server 1.0 \nmail 1.0 \n").unwrap();
    let applied = removals.apply_plan(&["server"]);
    let why = applied.explain_skip(&removals.identify("server"));
    assert!(why.contains("no longer the ones"), "{why}");
    assert_eq!(removals.count_runs(), 0);
}

#[test]
fn what_only_the_administrator_is_told_refuses_the_item_too() {
    const SUDO: &str = "[ \"$2\" = -v ] && exit 0
case \" $* \" in *' --simulate '*) ANSWER;; esac
[ \"$1 $2 $3\" = '-H -n --' ] || exit 9
shift 3; exec \"$@\"";
    for (answer, expected) in [
        ("echo 'Remv draw [1.0]' > /dev/null", ""),
        ("echo 'tool 1.0' >> goes/draw", "so nothing was removed"),
        ("echo > goes/draw", "so nothing was removed"),
        ("echo 'E: broken settings' >&2; exit 100", "broken settings"),
    ] {
        let mut removals = Removals::with_apt();
        removals.install("draw", "").install("tool", "library");
        let sudo = SUDO.replace("ANSWER", answer);
        removals.system.add_system_program("sudo", &sudo);
        let applied = removals.apply(&["draw"]);
        let id = removals.identify("draw");
        if expected.is_empty() {
            assert_eq!(*applied.outcome(&id), Outcome::Removed);
            continue;
        }
        let why = applied.explain_skip(&id);
        assert!(why.contains(expected), "{why}");
        assert_eq!(removals.count_runs(), 0);
    }
}

#[test]
fn a_removal_is_not_held_back_by_what_goes_to_the_trash() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "");
    removals.workshop.plan = removals.scan();
    let folder = removals.workshop.home.create_folder("Downloads/old");
    let old = with_method(removals.workshop.home.describe(&folder), Method::Trash);
    removals.workshop.add_item(Item {
        label: "old".into(),
        ..old
    });
    let applied = removals.apply_plan(&["draw", "old"]);
    let draw = removals.identify("draw");
    assert_eq!(*applied.outcome(&draw), Outcome::Removed);
}
