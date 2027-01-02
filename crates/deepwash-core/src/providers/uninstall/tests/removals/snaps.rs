use std::fs;

use super::fixtures::Removals;
use crate::applications::Source;
use crate::journal::Outcome;
use crate::model::{Risk, State};

const SNAP: &str = "printf '%s\\n' \"$*\" >> asked
if [ \"$1\" = list ]; then /bin/cat list; exit 0; fi
echo \"$2\" >> order; /bin/grep -v \"^$2 \" list > left; /bin/mv left list";

const TITLES: &str = "Name Version Rev Tracking Publisher Notes\n";

pub fn prepare() -> Removals {
    let removals = Removals::of(Source::Snap);
    removals.install("draw", "");
    removals.append("list", TITLES);
    removals.append("list", "draw 1.0 97 latest/stable someone -\n");
    removals.append("list", "drawing 1.0 5 latest/stable someone -\n");
    removals.system.add_system_program("snap", SNAP);
    removals
}

#[test]
fn a_snap_goes_with_its_data_and_says_so() {
    let mut removals = prepare();
    removals.workshop.home.create_file("snap/draw/common/notes");
    let item = removals.find("draw");
    assert_eq!(removals.scan().items.len(), 1);
    let mut details = item.details.iter();
    let too = details.find(|(name, _)| name == "Goes too");
    assert!(too.unwrap().1.contains("keeps a copy for about 30 days"));
    assert_eq!(item.state, State::Available);
    assert_eq!(item.risk, Risk::Data);
    let mut reasons = item.list_reasons_not_ticked();
    assert!(reasons.next().unwrap().contains("every account"));
    let changed: Vec<_> = item.target.list_folders_changed_too().collect();
    let data = removals.system.in_root("var/snap/draw");
    assert_eq!(changed, [data, removals.system.in_home("snap/draw")]);
    let applied = removals.apply(&["draw"]);
    let id = removals.identify("draw");
    assert_eq!(*applied.outcome(&id), Outcome::Removed);
    let asked = removals.system.read("asked");
    assert!(asked.contains("\nremove draw\n"), "{asked}");
}

#[test]
fn a_snap_that_was_updated_since_stays() {
    let mut removals = prepare();
    removals.workshop.plan = removals.scan();
    let list = removals.system.root.join("list");
    fs::write(
        list,
        format!("{TITLES}draw 1.1 98 latest/stable someone -\n"),
    )
    .unwrap();
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_skip(&removals.identify("draw"));
    assert!(why.contains("no longer the ones"), "{why}");
    assert_eq!(removals.count_runs(), 0);
}

#[test]
fn a_snap_with_data_of_the_system_or_a_kept_folder_cannot_be_ticked() {
    let removals = prepare();
    let data = removals.system.in_root("var/snap/draw/common");
    removals.system.fill(&data, 10);
    let why = removals.explain("draw");
    assert!(why.contains("snap save draw"), "{why}");

    let mut removals = prepare();
    let mine = removals.system.in_home("snap/draw/common/mine");
    removals.system.fill(&mine, 10);
    assert_eq!(removals.find("draw").state, State::Available);
    removals.workshop.keep = vec![mine];
    assert!(removals.explain("draw").contains("keep list"));
}
