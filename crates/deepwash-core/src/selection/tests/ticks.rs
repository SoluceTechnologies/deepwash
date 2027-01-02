use super::fixtures::*;
use crate::model::{
    Item, Method, OwnerCommand, Plan, Risk, Selection, SelectionError, Size, State, Target, Ticks,
};

struct RandomNumbers(u64);

impl RandomNumbers {
    fn draw_below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % limit
    }

    fn is_one_in(&mut self, limit: usize) -> bool {
        self.draw_below(limit) == 0
    }
}

const NAMES: [&str; 3] = ["app", "target", "gen"];

fn turn_into_a_command(folder: Item, names: &[&str], random: &mut RandomNumbers) -> Item {
    let also_changes = (0..random.draw_below(3)).map(|_| {
        let depth = 1 + random.draw_below(3);
        let names = (0..depth).map(|_| NAMES[random.draw_below(NAMES.len())]);
        names.collect()
    });
    Item {
        id: format!("owner:{}", folder.id),
        target: Target::Owner {
            command: OwnerCommand::PnpmStorePrune,
            command_line: vec!["tool".into(), "prune".into()],
            passed_on: Vec::new(),
            extra: Vec::new(),
            also_changes: also_changes.collect(),
            place: Some(names.iter().collect()),
            shown: None,
        },
        ..folder
    }
}

fn build_random_item(random: &mut RandomNumbers) -> Item {
    let depth = 1 + random.draw_below(4);
    let names: Vec<&str> = (0..depth)
        .map(|_| NAMES[random.draw_below(NAMES.len())])
        .collect();
    let bytes = u64::try_from(random.draw_below(100)).unwrap();
    let mut item = build_folder(&names, bytes);
    if let Target::Path { method, .. } = &mut item.target {
        let others = [
            (Method::EmptyContents, "-emptied"),
            (Method::Trash, "-trashed"),
        ];
        if let Some((other, end)) = others.get(random.draw_below(5)) {
            *method = *other;
            item.id.push_str(end);
        }
    }
    if random.is_one_in(4) {
        item = turn_into_a_command(item, &names, random);
    }
    if random.is_one_in(3) {
        item = build_item(&format!("object-{}", random.draw_below(12)));
        item.size = Size::Estimated(bytes);
    }
    if random.is_one_in(4) {
        let blocker = format!("object-{}", random.draw_below(12));
        item.blocked_by.push(blocker);
    }
    item.preselected = random.is_one_in(2);
    if random.is_one_in(6) {
        item.risk = Risk::Data;
    }
    if random.is_one_in(8) {
        item.state = State::Protected("kept".into());
    }
    item
}

fn build_random_plan(random: &mut RandomNumbers) -> Plan {
    let count = 1 + random.draw_below(10);
    let mut plan = build_plan((0..count).map(|_| build_random_item(random)));
    if random.is_one_in(3) {
        let mut hidden = build_random_item(random);
        hidden.id.push_str("-hidden");
        plan.hidden.push(hidden);
    }
    plan
}

fn assert_nothing_goes_in_another_way(plan: &Plan, selection: &Selection) {
    let ticked = plan.items.iter().filter(|item| selection.holds(item));
    let folders: Vec<_> = ticked
        .filter_map(|item| match &item.target {
            Target::Path { path, method, .. } => Some((path, *method)),
            Target::Docker { .. } | Target::Owner { .. } | Target::Report { .. } => None,
        })
        .collect();
    for (holder, holder_method) in &folders {
        let held = folders.iter().filter(|(path, _)| path.starts_with(holder));
        for (path, method) in held {
            let is_allowed = match method {
                _ if path == holder => method == holder_method,
                Method::Delete => true,
                Method::EmptyContents => false,
                Method::Trash => *holder_method == Method::Trash,
            };
            assert!(is_allowed, "{plan:#?}");
        }
    }
}

struct Pair {
    plan: Plan,
    ticks: Ticks,
    quick: Selection,
    slow: Selection,
}

impl Pair {
    fn open(plan: Plan) -> Self {
        let slow = Selection::preselected(&plan);
        Self {
            ticks: Ticks::read(&plan, &slow),
            quick: slow.clone(),
            slow,
            plan,
        }
    }

    fn change(&mut self, random: &mut RandomNumbers) {
        let Self {
            plan,
            ticks,
            quick,
            slow,
        } = self;
        let every_position = 0..plan.items.len();
        let position = random.draw_below(plan.items.len());
        let id = plan.items[position].id.clone();
        match random.draw_below(8) {
            0 => {
                ticks.tick_without_data(plan, quick, every_position);
                slow.select_all(plan);
            }
            1 => {
                ticks.untick(plan, quick, every_position);
                slow.clear();
            }
            2 => {
                if slow.apply_flags(plan, &[], &[id]).is_ok() {
                    ticks.exclude(plan, quick, position);
                }
            }
            _ => {
                let refusal = ticks.explain_refusal(plan, quick, position);
                let changed = ticks.toggle(plan, quick, position).map(|_| ());
                let expected = slow.toggle(plan, &id).map(|_| ());
                assert_eq!(changed, expected);
                if let Err(expected) = expected {
                    assert_eq!(refusal, Some(expected));
                }
            }
        }
    }

    fn compare(&self) {
        let Self {
            plan,
            ticks,
            quick,
            slow,
        } = self;
        assert_eq!(quick, slow, "{plan:#?}");
        assert_nothing_goes_in_another_way(plan, slow);
        assert_eq!(ticks.total(plan), slow.total(plan), "{plan:#?}");
        let items = plan.items.iter().enumerate();
        let ticked = items.filter(|(_, item)| slow.holds(item));
        let ticked: Vec<usize> = ticked.map(|(position, _)| position).collect();
        let marked = (0..plan.items.len()).filter(|position| ticks.holds(*position));
        assert_eq!(marked.collect::<Vec<_>>(), ticked);
        assert_eq!(ticks.count(), ticked.len());
    }
}

#[test]
fn quick_changes_give_the_same_selection_as_reading_the_whole_plan() {
    for seed in 0..4_000 {
        let mut random = RandomNumbers(seed);
        let mut pair = Pair::open(build_random_plan(&mut random));
        pair.compare();
        for _ in 0..12 {
            pair.change(&mut random);
            pair.compare();
        }
    }
}

#[test]
fn exclusions_of_an_earlier_scan_hold_in_a_new_one() {
    let outer = || build_folder(&["app", "target"], 2);
    let inner = || build_folder(&["app", "target", "inner"], 1);
    let old = build_plan([inner()]);
    let mut earlier = Selection::preselected(&old);
    Ticks::read(&old, &earlier).exclude(&old, &mut earlier, 0);
    let new = build_plan([outer()]);
    let mut selection = Selection::preselected(&new);
    let mut ticks = Ticks::read(&new, &selection);
    assert!(ticks.holds(0));
    ticks.adopt_exclusions(&new, &mut selection, &earlier);
    assert!(!ticks.holds(0) && !selection.holds(&new.items[0]));
    let refusal = ticks.toggle(&new, &mut selection, 0).unwrap_err();
    assert!(matches!(refusal, SelectionError::HoldsExcluded { .. }));
}

#[test]
fn an_item_inside_another_ticked_one_goes_with_it() {
    let outer = build_folder(&["app", "target"], 2);
    let inner = build_folder(&["app", "target", "inner"], 1);
    let mut twin = inner.clone();
    twin.id = "twin".into();
    let plan = build_plan([inner, outer, twin]);
    let selection = Selection::preselected(&plan);
    let ticks = Ticks::read(&plan, &selection);
    let goes_along = |position| ticks.goes_with_another(position);
    assert_eq!([0, 1, 2].map(goes_along), [true, false, true]);
    assert_eq!(ticks.find("twin"), Some(2));
    assert_eq!(ticks.find("missing"), None);
}
