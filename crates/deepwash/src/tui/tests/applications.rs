use std::path::PathBuf;
use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report, StillThere};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{
    Item, Method, OwnerCommand, Risk, ScanEvent, Size, State, Target, Tool, WhyNotAvailable,
};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{build_folder, leave_unticked};
use super::recorded::compare;
use crate::tui::message::{Effect, Message, Screen, Stage};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];
const VIDEO: &str = "application:flatpak-user:org.acme.VideoStudio/x86_64/stable";
const OFFICE: &str = "application:apt:office-suite";
const VIDEO_CACHE: &str = "/home/zoe/.var/app/org.acme.VideoStudio/cache";
const VIDEO_DATA: &str = "/home/zoe/.var/app/org.acme.VideoStudio";

fn build_application(name: &str, id: &str, size: u64, facts: &[(&str, &str)]) -> Item {
    let source = id.split(':').nth(1).unwrap();
    let words = facts.iter().find(|(name, _)| *name == "Starts");
    let words = words.map_or("", |(_, words)| words);
    Item {
        id: id.into(),
        tool: Tool::Uninstall,
        group: source.into(),
        label: name.into(),
        details: facts
            .iter()
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect(),
        target: Target::Owner {
            command: OwnerCommand::AptRemove,
            command_line: words.split(' ').map(str::to_string).collect(),
            passed_on: Vec::new(),
            extra: vec![id.into()],
            place: None,
            also_changes: Vec::new(),
            shown: None,
        },
        risk: Risk::Costly,
        preselected: false,
        last_used: None,
        ..build_folder("", "", "", Size::Estimated(size), 0)
    }
}

fn refuse(item: Item, reason: &str, in_short: &'static str) -> Item {
    Item {
        state: State::Skipped(WhyNotAvailable::new(reason, in_short)),
        ..item
    }
}

fn leave_behind(owner: &Item, kind: &str, place: &str, size: u64, days: u32) -> Item {
    let mut item = build_folder("", "", "", Size::Exact(size), days);
    if let Target::Path { path, method, .. } = &mut item.target {
        *path = PathBuf::from(place);
        *method = Method::Trash;
    }
    Item {
        id: place.into(),
        tool: Tool::Uninstall,
        group: owner.group.clone(),
        label: format!("{kind} of {}", owner.label),
        details: vec![
            ("Path".into(), place.into()),
            ("Holds".into(), format!("its {}", kind.to_lowercase())),
            (
                "Tied by".into(),
                "its identifier, org.acme.VideoStudio".into(),
            ),
        ],
        risk: Risk::Costly,
        preselected: false,
        blocked_by: vec![owner.id.clone()],
        ..item
    }
}

pub fn list_applications() -> Vec<Item> {
    let video = build_application(
        "Video Studio",
        VIDEO,
        1_900_000_000,
        &[
            ("Package", "org.acme.VideoStudio/x86_64/stable"),
            ("What goes", "org.acme.VideoStudio/x86_64/stable"),
            (
                "Starts",
                "/usr/bin/flatpak uninstall --noninteractive --no-related --user app/org.acme.VideoStudio/x86_64/stable",
            ),
            (
                "May go too",
                "a runtime that is out of support, when nothing needs it any more",
            ),
        ],
    );
    let cache = format!("{VIDEO_DATA}/cache");
    let cache = leave_behind(&video, "Cache", &cache, 210_000_000, 2);
    let data = leave_behind(&video, "Data", VIDEO_DATA, 3_400_000_000, 2);
    let data = leave_unticked(
        data,
        Risk::Data,
        "it may hold files that exist nowhere else",
    );
    let office = build_application(
        "Office Suite",
        OFFICE,
        720_000_000,
        &[
            ("Package", "office-suite"),
            ("Version", "7.2"),
            (
                "What goes",
                "office-suite 7.2, office-draw 7.2, office-help-en 7.2, office-writer 7.2",
            ),
            (
                "Starts",
                "sudo -H /usr/bin/apt-get remove --assume-yes office-suite:native",
            ),
            (
                "What stays",
                "its settings in /etc, its files in your home folder, and the packages that only it needed",
            ),
            ("Rights", "administrator"),
        ],
    );
    let mut office = leave_unticked(office, Risk::Costly, "it also uninstalls 'Office Draw'");
    office.risk = Risk::Data;
    let photo = build_application(
        "Photo Desk",
        "application:snap:photo-desk",
        640_000_000,
        &[
            ("Package", "photo-desk"),
            ("Starts", "sudo -H /usr/bin/snap remove photo-desk"),
            (
                "Goes too",
                "/home/zoe/snap/photo-desk, of which snap keeps a copy for about 30 days",
            ),
        ],
    );
    let photo = leave_unticked(
        photo,
        Risk::Data,
        "snap also deletes its data, for every account of this computer",
    );
    let notes = build_application(
        "Notes",
        "application:apt:notes",
        48_000_000,
        &[
            ("Package", "notes"),
            (
                "Starts",
                "sudo -H /usr/bin/apt-get remove --assume-yes notes:native",
            ),
        ],
    );
    let files = build_application(
        "Files",
        "application:apt:files",
        9_000_000,
        &[("Package", "files")],
    );
    let files = refuse(files, "the desktop needs it", "needed by the system");
    let chat = build_application(
        "Chat",
        "application:snap:chat",
        310_000_000,
        &[("Package", "chat")],
    );
    let chat = refuse(
        chat,
        "chat is running. Close it first, then try again",
        "running",
    );
    vec![video, cache, data, office, photo, notes, chat, files]
}

fn see_applications() -> Person {
    Person::see(Tool::Uninstall, list_applications())
}

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

fn select(person: &mut Person, ids: &[&str]) {
    for id in ids {
        person.press(KeyCode::Home);
        while person.name_item_at_cursor() != *id {
            person.press(KeyCode::Down);
        }
        person.type_key(' ');
    }
}

fn choose_some() -> Person {
    let mut person = see_applications();
    select(&mut person, &[VIDEO, VIDEO_CACHE, VIDEO_DATA, OFFICE]);
    person.press(KeyCode::Enter);
    person
}

#[test]
fn a_complete_list_of_applications() {
    compare_every_size(see_applications(), "applications");
}

#[test]
fn a_review_of_applications_says_everything_that_goes() {
    compare_every_size(choose_some(), "application_review");
    let mut person = choose_some();
    person.resize(60, 16);
    let mut pages = String::new();
    for _ in 0..60 {
        pages.push_str(&person.look());
        person.press(KeyCode::Down);
    }
    let words: Vec<&str> = pages.split_whitespace().collect();
    let shown = words.join(" ");
    for package in [
        "office-suite 7.2,",
        "office-draw 7.2,",
        "office-help-en",
        "office-writer 7.2",
    ] {
        assert!(shown.contains(package), "{package}");
    }
}

#[test]
fn the_last_question_counts_the_applications() {
    let mut person = choose_some();
    person.press(KeyCode::Enter);
    compare_every_size(person, "application_question");
}

#[test]
fn a_result_names_what_stays_and_what_appeared() {
    let mut person = choose_some();
    person.press(KeyCode::Enter);
    let effects = person.type_key('y');
    assert!(matches!(effects[..], [Effect::Apply(_)]));
    let failure = "apt-get also removed what was not shown: office-fonts. To install it again, type 'sudo apt-get install office-fonts'";
    for (id, outcome) in [
        (VIDEO, Outcome::Removed),
        (OFFICE, Outcome::Failed(failure.into())),
        (VIDEO_DATA, Outcome::Trashed),
    ] {
        person
            .app
            .update(Message::Apply(ApplyEvent::Started(id.into())));
        person.app.update(Message::Apply(ApplyEvent::Finished {
            id: id.into(),
            freed: Size::Estimated(if outcome == Outcome::Removed {
                1_900_000_000
            } else {
                0
            }),
            outcome,
        }));
    }
    let report = Report {
        removed: 1,
        trashed: 1,
        failed: 1,
        freed: Size::Estimated(1_900_000_000),
        in_trash: Size::Exact(3_400_000_000),
        in_trash_at: Some("/home/zoe/.local/share/Trash".into()),
        still_there: vec![
            StillThere::NotSelected("/home/zoe/.config/made-up".into()),
            StillThere::NotShown("/home/zoe/.var/app/org.acme.New".into()),
        ],
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    compare_every_size(person, "application_result");
}

#[test]
fn nothing_is_selected_and_select_all_does_nothing_and_says_why() {
    let mut person = see_applications();
    assert_eq!(person.list().ticks.count(), 0);
    person.type_key('a');
    assert_eq!(person.list().ticks.count(), 0);
    assert!(
        person
            .read_notice()
            .contains("choose each application yourself")
    );
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::List);
    person.type_key('g');
    assert!(person.read_notice().contains("one list"));
    person.type_key('K');
    assert!(
        person
            .read_notice()
            .contains("nothing goes that you did not select")
    );
}

#[test]
fn a_leftover_goes_only_with_its_application() {
    let mut person = see_applications();
    select(&mut person, &[VIDEO_CACHE]);
    assert_eq!(person.list().ticks.count(), 0);
    assert!(person.read_notice().contains("before Video Studio"));
    select(&mut person, &[VIDEO, VIDEO_CACHE]);
    assert_eq!(person.list().ticks.count(), 2);
    select(&mut person, &[VIDEO]);
    assert_eq!(person.list().ticks.count(), 0);
}

fn list_shown(person: &Person) -> Vec<&str> {
    let list = person.list();
    let positions = list.view.iterate_positions();
    positions
        .map(|position| list.findings.plan.items[position].label.as_str())
        .collect()
}

#[test]
fn sorting_and_filtering_keep_leftovers_below_their_application() {
    let mut person = see_applications();
    let by_size = [
        "Video Studio",
        "Cache of Video Studio",
        "Data of Video Studio",
        "Office Suite",
        "Photo Desk",
        "Notes",
        "Chat",
        "Files",
    ];
    assert_eq!(list_shown(&person), by_size);
    person.type_key('s');
    assert!(person.read_notice().contains("by name"));
    let by_name = [
        "Notes",
        "Office Suite",
        "Photo Desk",
        "Video Studio",
        "Cache of Video Studio",
        "Data of Video Studio",
        "Chat",
        "Files",
    ];
    assert_eq!(list_shown(&person), by_name);
    person.type_key('s');
    assert_eq!(list_shown(&person), by_size);
    person.type_key('/');
    for letter in "cache".chars() {
        person.type_key(letter);
    }
    person.press(KeyCode::Enter);
    assert_eq!(
        list_shown(&person),
        ["Video Studio", "Cache of Video Studio"]
    );
}

#[test]
fn applications_appear_while_their_package_manager_is_still_asked() {
    let mut person = Person::open(Screen::Uninstall);
    let [video, .., files] = &list_applications()[..] else {
        panic!();
    };
    let seen = |item: &Item| refuse(item.clone(), "Deepwash still looks at it", "not available");
    for item in [video, files] {
        let event = ScanEvent::Seen(seen(item));
        person.app.update(Message::Scan(Tool::Uninstall, event));
    }
    let awaited = "Waiting for Snap, Flatpak. The first list takes longer on a slow disk.";
    person
        .app
        .update(Message::ScanWaits(Tool::Uninstall, awaited.into()));
    person.wait(Duration::from_secs(1));
    person.type_key(' ');
    assert_eq!(person.list().ticks.count(), 0);
    for size in [(100, 30), (60, 16)] {
        compare(&mut person, "applications_arriving", size);
    }
    let event = ScanEvent::Item(video.clone());
    person.app.update(Message::Scan(Tool::Uninstall, event));
    assert_eq!(list_shown(&person), ["Video Studio", "Files"]);
}

#[test]
fn the_overview_asks_nothing_about_applications_and_their_page_does() {
    let mut person = Person::open(Screen::Overview);
    let effects = person.type_key('r');
    let scans_applications = |effect: &Effect| matches!(effect, Effect::StartScan(Tool::Uninstall));
    assert!(!effects.iter().any(scans_applications));
    let effects = person.open_page(Screen::Uninstall);
    assert!(effects.iter().any(scans_applications));
}
