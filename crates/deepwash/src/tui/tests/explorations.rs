use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use deepwash_core::model::{FileIdentity, Size};
use deepwash_core::platform::{Kind, Meta};
use deepwash_core::providers::analyze::Marked;
use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{ONE_DAY, tell_opening};
use crate::commands::Allowed;
use crate::exit::Failure;
use crate::tui::explorer::{ExplorerNews, ExplorerTask, Listing, Walked};
use crate::tui::message::{Effect, Message, Screen};

pub const ROOT: &str = "/home/zoe";
pub const READ: EntryKind = EntryKind::Folder(FolderState::Read);
pub const WALKING: EntryKind = EntryKind::Folder(FolderState::Walking);
pub const GB: u64 = 1_000_000_000;
pub const MB: u64 = 1_000_000;

pub fn build_entry(name: &str, kind: EntryKind, size: Size, days: u32) -> FolderEntry {
    let is_mounted = matches!(kind, EntryKind::Folder(FolderState::MountPoint { .. }));
    let is_folder = matches!(kind, EntryKind::Folder(_) | EntryKind::FolderNotWalked);
    let newest = tell_opening() - ONE_DAY * days;
    FolderEntry {
        name: name.into(),
        id: None,
        kind,
        size,
        files: if is_folder {
            size.known_bytes() / MB
        } else {
            0
        },
        newest: (!is_mounted).then_some(newest),
        holds_shared_files: false,
        imprint: size.known_bytes(),
        shown: (!is_mounted).then(|| Meta {
            identity: FileIdentity {
                volume: 1,
                file: name.bytes().map(u128::from).sum(),
                created: Some(UNIX_EPOCH),
            },
            kind: if is_folder { Kind::Dir } else { Kind::File },
            allocated: Some(size.known_bytes()),
            len: size.known_bytes(),
            links: Some(1),
            modified: newest,
            status_changed: None,
            owner_is_me: Some(true),
        }),
    }
}

pub fn list_home(grown: u64) -> Vec<FolderEntry> {
    let kind = if grown == 0 { READ } else { WALKING };
    let size = |bytes: u64| {
        if grown == 0 {
            Size::Exact(bytes)
        } else {
            Size::AtLeast(bytes / 100 * grown)
        }
    };
    vec![
        build_entry("Videos", kind, size(212 * GB), 3),
        build_entry("Projects", kind, size(96 * GB), 0),
        build_entry("Pictures", kind, size(41 * GB), 12),
        build_entry("Music", kind, size(18 * GB), 410),
        build_entry("Documents", kind, size(3_200 * MB), 1),
        build_entry(
            "old-laptop.img",
            EntryKind::File,
            Size::Exact(12 * GB),
            1_204,
        ),
        build_entry("notes.txt", EntryKind::File, Size::Exact(4_096), 2),
    ]
}

pub fn build_listing(folder: &Path, size: Size, entries: Vec<FolderEntry>) -> Listing {
    let files = size.known_bytes() / MB;
    Listing::build(folder.to_path_buf(), size, files, entries)
}

pub fn list_largest(folder: &Path) -> Listing {
    let files = [
        ("old-laptop.img", 12 * GB, 1_204),
        ("Videos/2019/may/wedding.mkv", 9_400 * MB, 2_800),
        ("Videos/2024/trip-to-the-sea.mkv", 7_100 * MB, 600),
        ("Projects/maps/data/europe.pbf", 2_900 * MB, 30),
        ("Music/live/concert.flac", 800 * MB, 410),
    ];
    let files = files
        .map(|(name, bytes, days)| build_entry(name, EntryKind::File, Size::Exact(bytes), days));
    build_listing(folder, Size::Exact(382_200 * MB), files.into())
}

pub fn tell(person: &mut Person, news: ExplorerNews) -> Vec<Effect> {
    person.app.update(Message::Explorer(news))
}

pub fn find_walk(person: &Person) -> u64 {
    let mut numbers = 0..;
    let found = numbers.find(|number| person.app.explorer.is_about(*number));
    found.unwrap()
}

pub fn start_walk(person: &mut Person) -> Vec<Effect> {
    let walk = find_walk(person);
    let root = ROOT.into();
    tell(person, ExplorerNews::Started { walk, root })
}

pub fn end_walk(person: &mut Person, outcome: Result<Walked, Failure>) -> Vec<Effect> {
    let walk = find_walk(person);
    tell(person, ExplorerNews::Ended { walk, outcome })
}

pub fn build_walked() -> Walked {
    Walked {
        root: ROOT.into(),
        ..Walked::default()
    }
}

pub fn read_question(effects: &[Effect]) -> Marked {
    match effects {
        [Effect::Explore(ExplorerTask::AskTheGate { root, mark })] => {
            assert_eq!(root, Path::new(ROOT));
            (**mark).clone()
        }
        other => panic!("the gate was to be asked, not {other:?}"),
    }
}

pub fn judge(person: &mut Person, mark: Marked, objection: Option<&str>) {
    let refusal = objection.map(|reason| Err(reason.to_string()));
    let (mark, answer) = (Box::new(mark), refusal.unwrap_or(Ok(Allowed::default())));
    assert!(tell(person, ExplorerNews::Judged { mark, answer }).is_empty());
}

pub fn select(person: &mut Person) {
    let effects = person.type_key(' ');
    if !effects.is_empty() {
        judge(person, read_question(&effects), None);
    }
}

pub fn read_request(effects: &[Effect]) -> (u64, PathBuf) {
    match effects {
        [Effect::Explore(ExplorerTask::Open { request, folder })] => (*request, folder.clone()),
        other => panic!("a folder was to be opened, not {other:?}"),
    }
}

pub fn answer(person: &mut Person, effects: &[Effect], size: Size, entries: Vec<FolderEntry>) {
    let (request, folder) = read_request(effects);
    let listing = build_listing(&folder, size, entries);
    assert!(tell(person, ExplorerNews::Opened { request, listing }).is_empty());
}

pub fn start_exploring() -> Person {
    start_exploring_as(Person::open(Screen::Analyze))
}

pub fn start_exploring_as(mut person: Person) -> Person {
    let effects = start_walk(&mut person);
    answer(
        &mut person,
        &effects,
        Size::AtLeast(140 * GB),
        list_home(37),
    );
    person
}

pub fn finish_walk(person: &mut Person) -> Vec<Effect> {
    let root = Path::new(ROOT);
    let mut oldest = list_largest(root);
    oldest
        .entries
        .retain(|entry| entry.newest < Some(tell_opening() - ONE_DAY * 365));
    let walked = Walked {
        root: root.into(),
        largest: list_largest(root),
        oldest: build_listing(root, oldest.size, oldest.entries),
        marked: person.app.explorer.marks.list(),
    };
    end_walk(person, Ok(walked))
}

pub fn see_home() -> Person {
    see_home_as(start_exploring())
}

pub fn see_home_as(mut person: Person) -> Person {
    let effects = finish_walk(&mut person);
    let size = Size::Exact(382_200 * MB);
    answer(&mut person, &effects, size, list_home(0));
    person
}

pub fn name_entry_at_cursor(person: &Person) -> String {
    let (_, entry) = person.app.explorer.find_at_cursor().unwrap();
    entry.name.to_str().unwrap().into()
}

pub fn list_names(person: &Person) -> Vec<String> {
    let page = person.app.explorer.page();
    let entries = page.rows.iter().map(|row| &page.listing.entries[*row]);
    let names = entries.map(|entry| entry.name.to_str().unwrap().into());
    names.collect()
}

pub fn refresh(person: &mut Person, entries: Vec<FolderEntry>) {
    let effects = finish_walk(person);
    answer(person, &effects, Size::Exact(382 * GB), entries);
}

pub fn open_videos(person: &mut Person) {
    person.press(KeyCode::Home);
    assert_eq!(name_entry_at_cursor(person), "Videos");
    let effects = person.press(KeyCode::Enter);
    let entries = vec![
        build_entry("2019", READ, Size::Exact(150 * GB), 2_000),
        build_entry("2024", READ, Size::Exact(62 * GB), 3),
    ];
    answer(person, &effects, Size::Exact(212 * GB), entries);
}

pub fn go_to(person: &mut Person, wanted: &str) {
    person.press(KeyCode::Home);
    while name_entry_at_cursor(person) != wanted {
        person.press(KeyCode::Down);
    }
}
