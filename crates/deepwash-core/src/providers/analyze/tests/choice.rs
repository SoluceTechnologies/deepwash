use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::model::{
    FileIdentity, Method, Plan, Risk, Selection, SelectionError, Size, State, Target, Tool, Weight,
    add_sizes,
};
use crate::platform::{Kind, Meta};
use crate::providers::analyze::{Marked, plan_removal};
use crate::scan::{EntryKind, FolderEntry, FolderState};

const ROOT: &str = "/home/zoe/videos";

fn mark(path: &str, kind: Kind, size: Size) -> Marked {
    Marked {
        path: path.into(),
        shown: Meta {
            identity: FileIdentity {
                volume: 1,
                file: path.len() as u128,
                created: None,
            },
            kind,
            allocated: Some(size.known_bytes()),
            len: size.known_bytes(),
            links: Some(1),
            modified: SystemTime::UNIX_EPOCH,
            status_changed: None,
            owner_is_me: Some(true),
        },
        size,
        files: 1,
        holds_shared_files: false,
        newest: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(9)),
        imprint: 7,
    }
}

fn plan(marks: &[Marked]) -> Plan {
    plan_removal(Path::new(ROOT), marks)
}

fn read_reason(plan: &Plan) -> &str {
    match &plan.items[0].state {
        State::Skipped(reason) => &reason.text,
        other => panic!("a refusal was expected, not {other:?}"),
    }
}

#[test]
fn each_mark_is_one_item_that_nothing_selects() {
    let marks = [
        mark(
            "/home/zoe/videos/2019",
            Kind::Dir,
            Size::AtLeast(7_000_000_000),
        ),
        mark(
            "/home/zoe/videos/a/film.mkv",
            Kind::File,
            Size::Exact(4_000),
        ),
    ];
    let plan = plan(&marks);
    assert_eq!(plan.items.len(), 2);
    for (item, mark) in plan.items.iter().zip(&marks) {
        assert_eq!(item.id, mark.path.to_str().unwrap());
        assert_eq!(item.tool, Tool::Analyze);
        assert_eq!(item.risk, Risk::Data);
        assert_eq!(item.state, State::Available);
        assert_eq!((item.size, item.last_used), (mark.size, mark.newest));
        assert_eq!(item.reasons_not_ticked[0].weight, Weight::Decided);
        assert_eq!(item.reasons_not_ticked[0].text, "you chose it yourself");
        assert_eq!(
            item.target,
            Target::Path {
                path: mark.path.clone(),
                root: PathBuf::from(ROOT),
                identity: mark.shown.identity,
                method: Method::Trash,
            }
        );
    }
    assert_eq!(plan.items[1].group, ROOT);
    assert!(!plan.items.iter().any(|item| item.preselected));
    let mut selection = Selection::preselected(&plan);
    assert!(!plan.items.iter().any(|item| selection.holds(item)));
    selection.toggle(&plan, &plan.items[0].id).unwrap();
    assert!(selection.holds(&plan.items[0]) && !selection.holds(&plan.items[1]));
}

#[test]
fn a_mark_inside_another_counts_once_in_the_total() {
    let plan = plan(&[
        mark(
            "/home/zoe/videos/2019/may.mkv",
            Kind::File,
            Size::Exact(3_000),
        ),
        mark("/home/zoe/videos/2019", Kind::Dir, Size::Exact(5_000)),
        mark("/home/zoe/videos/2020", Kind::Dir, Size::Exact(1_000)),
    ]);
    let items: Vec<_> = plan.items.iter().collect();
    assert_eq!(add_sizes(&items), Size::Exact(6_000));
}

#[test]
fn the_analysed_folder_itself_cannot_be_marked() {
    for (path, expected) in [
        (ROOT, "the folder that you analyse"),
        ("/home/zoe", "outside"),
        ("/home/zoe/videos-old", "outside"),
    ] {
        let plan = plan(&[mark(path, Kind::Dir, Size::Exact(1))]);
        let reason = read_reason(&plan);
        assert!(reason.contains(expected), "{reason}");
        let refused = Selection::preselected(&plan).toggle(&plan, path);
        assert!(matches!(refused, Err(SelectionError::Unavailable { .. })));
    }
}

#[test]
fn a_name_and_a_number_read_as_on_the_other_pages() {
    let path = format!("{ROOT}/100 %");
    let plan = plan(&[Marked {
        files: 18_000,
        ..mark(&path, Kind::Dir, Size::Exact(1))
    }]);
    assert_eq!(plan.items[0].label, "100 %");
    let files = ("Files".to_string(), "18,000".to_string());
    assert!(plan.items[0].details.contains(&files));
}

#[test]
fn a_name_that_acts_on_a_terminal_is_escaped() {
    let hostile = "/home/zoe/videos/\u{1b}[2J.mkv";
    let plan = plan(&[mark(hostile, Kind::File, Size::Exact(1))]);
    assert_eq!(plan.items[0].id, "/home/zoe/videos/%1B[2J.mkv");
    assert_eq!(plan.items[0].label, "\u{fffd}[2J.mkv");
    assert_eq!(plan.items[0].find_path(), Some(Path::new(hostile)));
}

fn describe_entry(kind: EntryKind, shown: Option<Meta>) -> FolderEntry {
    FolderEntry {
        name: "entry".into(),
        id: None,
        kind,
        size: Size::Exact(1),
        files: 3,
        newest: None,
        holds_shared_files: true,
        imprint: 7,
        shown,
    }
}

#[test]
fn only_what_was_read_whole_can_be_marked() {
    let path = Path::new("/home/zoe/videos/entry");
    let shown = mark("/home/zoe/videos/entry", Kind::Dir, Size::Exact(1)).shown;
    let describe = |kind| Marked::describe(path, &describe_entry(kind, Some(shown.clone())));
    let folder = EntryKind::Folder;
    for kind in [folder(FolderState::Read), EntryKind::File, EntryKind::Link] {
        let marked = describe(kind).unwrap();
        assert_eq!((marked.files, marked.holds_shared_files), (3, true));
        assert_eq!(marked.path, path);
        let unseen = Marked::describe(path, &describe_entry(kind, None));
        assert!(unseen.unwrap_err().contains("could not be looked at"));
    }
    let refused = [
        folder(FolderState::Walking),
        folder(FolderState::PartlyRead),
        folder(FolderState::Unreadable),
        folder(FolderState::MountPoint { is_remote: false }),
        folder(FolderState::MountPoint { is_remote: true }),
        EntryKind::FolderNotWalked,
        EntryKind::Special,
    ];
    let reasons: HashSet<&str> = refused
        .map(|kind| describe(kind).unwrap_err())
        .into_iter()
        .collect();
    assert_eq!(reasons.len(), refused.len());
}

#[test]
fn a_mark_is_unchanged_only_while_what_was_shown_is_true() {
    type Change = fn(&mut Marked);
    let path = "/home/zoe/videos/2019";
    let changes: [(Change, [bool; 2]); 8] = [
        (|_| (), [true, true]),
        (|mark| mark.shown.identity.file += 1, [false, false]),
        (
            |mark| mark.shown.modified += Duration::from_secs(1),
            [false, false],
        ),
        (|mark| mark.newest = None, [false, false]),
        (|mark| mark.files += 1, [false, false]),
        (|mark| mark.imprint += 1, [false, false]),
        (|mark| mark.size = Size::Exact(9), [false, false]),
        (|mark| mark.shown.len += 4_096, [true, false]),
    ];
    for (change, expected) in changes {
        let kinds = [Kind::Dir, Kind::File];
        let found = kinds.map(|kind| {
            let earlier = mark(path, kind, Size::Exact(5));
            let mut latest = earlier.clone();
            change(&mut latest);
            earlier.is_unchanged(&latest)
        });
        assert_eq!(found, expected);
    }
    for (kind, expected) in [(Kind::Dir, true), (Kind::File, false)] {
        let mut earlier = mark(path, kind, Size::Exact(5));
        earlier.holds_shared_files = true;
        let mut latest = earlier.clone();
        latest.size = Size::Exact(9);
        assert_eq!(earlier.is_unchanged(&latest), expected);
    }
}
