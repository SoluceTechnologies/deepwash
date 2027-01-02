use std::path::PathBuf;
use std::time::SystemTime;

use crate::model::{
    FileIdentity, Item, Method, Plan, PlanRecorder, Risk, ScanEvent, Selection, Size, State,
    Target, Tool, Weight, WhyNotTicked,
};

fn announce(id: &str) -> Item {
    Item {
        id: id.into(),
        tool: Tool::Purge,
        group: "project".into(),
        label: id.into(),
        details: vec![("Kind".into(), "build output".into())],
        reasons_not_ticked: Vec::new(),
        target: Target::Path {
            path: PathBuf::from(id),
            root: PathBuf::new(),
            identity: FileIdentity {
                volume: 1,
                file: 1,
                created: None,
            },
            method: Method::Delete,
        },
        size: Size::Unknown,
        risk: Risk::Safe,
        preselected: false,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

fn size(id: &str, preselected: bool, reasons: &[&str]) -> ScanEvent {
    ScanEvent::Sized {
        id: id.into(),
        size: Size::Exact(10),
        last_used: Some(SystemTime::UNIX_EPOCH),
        preselected,
        added_reasons: reasons
            .iter()
            .map(|reason| WhyNotTicked::new(*reason, Weight::Lasting))
            .collect(),
    }
}

fn build_plan(events: impl IntoIterator<Item = ScanEvent>) -> Plan {
    let mut plan = Plan::default();
    let mut recorder = PlanRecorder::default();
    for event in events {
        recorder.record(&mut plan, event);
    }
    plan
}

#[test]
fn a_size_completes_the_item_it_names_and_no_other() {
    let plan = build_plan([
        ScanEvent::Item(announce("first")),
        ScanEvent::Item(announce("second")),
        size("first", true, &[]),
    ]);
    let expected = Item {
        size: Size::Exact(10),
        last_used: Some(SystemTime::UNIX_EPOCH),
        preselected: true,
        ..announce("first")
    };
    assert_eq!(plan.items, [expected, announce("second")]);
}

#[test]
fn reasons_found_while_measuring_are_added_to_the_known_ones() {
    let mut item = announce("item");
    item.reasons_not_ticked
        .push(WhyNotTicked::new("known", Weight::Lasting));
    let plan = build_plan([
        ScanEvent::Item(item),
        size("item", false, &["measured", "also measured"]),
    ]);
    let reasons: Vec<&str> = plan.items[0].list_reasons_not_ticked().collect();
    assert_eq!(reasons, ["known", "measured", "also measured"]);
    assert_eq!(plan.items[0].details[0].1, "build output");
}

#[test]
fn the_risk_goes_up_after_the_item_was_announced_and_never_down() {
    let measure = |id: &str, is_unique: bool| {
        let mut event = size(id, false, &[]);
        if let ScanEvent::Sized { added_reasons, .. } = &mut event {
            let weight = if is_unique {
                Weight::OnlyCopy
            } else {
                Weight::Lasting
            };
            added_reasons.push(WhyNotTicked::new("found late", weight));
        }
        event
    };
    let data = Item {
        risk: Risk::Data,
        ..announce("data")
    };
    let mut plan = build_plan([
        ScanEvent::Item(announce("raised")),
        ScanEvent::Item(announce("kept")),
        ScanEvent::Item(data),
        measure("raised", true),
        measure("kept", false),
        measure("data", false),
    ]);
    let risks: Vec<Risk> = plan.items.iter().map(|item| item.risk).collect();
    assert_eq!(risks, [Risk::Data, Risk::Safe, Risk::Data]);
    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert!(!selection.holds(&plan.items[0]) && selection.holds(&plan.items[1]));
    plan.items[0].preselected = true;
    assert!(!Selection::preselected(&plan).holds(&plan.items[0]));
}

#[test]
fn an_item_that_was_never_measured_is_not_ticked() {
    let plan = build_plan([
        ScanEvent::Item(announce("item")),
        size("another", true, &[]),
        ScanEvent::Progress { entries: 5 },
    ]);
    assert_eq!(plan.items, [announce("item")]);
    assert_eq!(Selection::preselected(&plan), Selection::default());
}

#[test]
fn an_item_that_is_not_available_stays_so_whatever_its_size_says() {
    let item = Item {
        state: State::Skipped("it is tracked".into()),
        ..announce("item")
    };
    let plan = build_plan([ScanEvent::Item(item.clone()), size("item", true, &[])]);
    assert_eq!(plan.items[0].state, item.state);
    assert_eq!(Selection::preselected(&plan), Selection::default());
}

#[test]
fn notes_are_kept_in_order() {
    let note = |text: &str| ScanEvent::Note(text.into());
    let complete = build_plan([note("one"), note("two")]);
    assert_eq!(complete.notes, ["one", "two"]);
    assert!(!complete.is_incomplete);
    let missed = ScanEvent::Missed("three".into());
    let incomplete = build_plan([note("one"), missed, note("two")]);
    assert_eq!(incomplete.notes, ["one", "three", "two"]);
    assert!(incomplete.is_incomplete);
}

#[test]
fn a_size_goes_to_the_latest_item_of_its_name() {
    let events = [
        ScanEvent::Item(announce("twin")),
        ScanEvent::Item(announce("twin")),
        size("twin", true, &[]),
    ];
    let sizes = build_plan(events).items.into_iter().map(|item| item.size);
    let sizes: Vec<Size> = sizes.collect();
    assert_eq!(sizes, [Size::Unknown, Size::Exact(10)]);
}

#[test]
fn what_is_only_seen_stands_on_a_page_until_its_item_comes_and_in_no_plan() {
    let seen = |size| Item {
        size: Size::Exact(size),
        ..announce("draw")
    };
    let events = || {
        [
            ScanEvent::Seen(seen(0)),
            ScanEvent::Waits("made-up".into()),
            ScanEvent::Item(seen(5)),
            ScanEvent::Seen(seen(0)),
        ]
    };
    for (mut recorder, count_when_seen) in [
        (PlanRecorder::default(), 0),
        (PlanRecorder::for_a_page(), 1),
    ] {
        let mut plan = Plan::default();
        for (event, count) in events()
            .into_iter()
            .zip([count_when_seen, count_when_seen, 1, 1])
        {
            recorder.record(&mut plan, event);
            assert_eq!(plan.items.len(), count);
        }
        assert_eq!(plan.items[0].size, Size::Exact(5));
        recorder.record(&mut plan, ScanEvent::Item(seen(7)));
        assert_eq!(plan.items.len(), 2);
    }
}
