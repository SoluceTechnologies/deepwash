use std::path::Path;
use std::{env, fs};

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{ScanEvent, Size, Tool};
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use super::objects::{build_engine, list_objects};
use super::person::{Person, choose_theme};
use super::plans::{finish, list_folders};
use crate::tui::message::{Msg, Screen};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (50, 14)];
const RECORD: &str = "DEEPWASH_TEST_RECORD_SCREENS";

fn compare(person: &mut Person, name: &str, (width, height): (u16, u16)) {
    person.resize(width, height);
    let screen = person.look();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tui/tests/screens");
    let file = folder.join(format!("{name}_{width}x{height}.txt"));
    if env::var_os(RECORD).is_some() {
        fs::write(&file, &screen).unwrap();
    }
    let expected = fs::read_to_string(&file).unwrap_or_default();
    let expected = expected.replace("\r\n", "\n");
    assert_eq!(
        screen,
        expected,
        "\n{screen}\nis not what {} holds. If it is right, run the test once with {RECORD}=1",
        file.display()
    );
}

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

#[test]
fn a_list_while_scanning() {
    let mut person = Person::open(Screen::Purge);
    for item in list_folders().into_iter().take(4) {
        let mut unsized_item = item.clone();
        unsized_item.size = Size::Unknown;
        unsized_item.last_used = None;
        let event = ScanEvent::Item(unsized_item);
        person.app.update(Msg::Scan(Tool::Purge, event));
        if item.label == "node_modules" {
            person.app.update(Msg::Scan(
                Tool::Purge,
                ScanEvent::Sized {
                    id: item.id,
                    size: item.size,
                    last_used: item.last_used,
                    preselected: true,
                    added_details: Vec::new(),
                },
            ));
        }
    }
    compare_every_size(person, "scanning");
}

#[test]
fn a_complete_list_of_folders() {
    compare_every_size(Person::see_folders(), "folders");
}

#[test]
fn a_complete_list_of_objects() {
    let mut person = Person::see_objects();
    person.go_to("volume:shop_data");
    compare_every_size(person, "objects");
}

fn tick_data() -> Person {
    let mut person = Person::see_objects();
    person.go_to("volume:shop_data");
    person.type_key(' ');
    person.press(KeyCode::Enter);
    person
}

#[test]
fn a_review_with_data() {
    compare_every_size(tick_data(), "review");
}

#[test]
fn a_confirmation_with_data() {
    let mut person = tick_data();
    person.press(KeyCode::Enter);
    compare_every_size(person, "confirm");
}

fn start_removal() -> Person {
    let mut person = Person::see_objects();
    for _ in 0..3 {
        person.press(KeyCode::Enter);
    }
    let ids = [
        "container:shop-web-1@default",
        "image:image without a name, 0ld0ld0ld0ld@default",
    ];
    let sizes = [Size::Exact(2_100_000), Size::Estimated(640_000_000)];
    for (id, freed) in ids.into_iter().zip(sizes) {
        person
            .app
            .update(Msg::Apply(ApplyEvent::Started(id.into())));
        let outcome = Outcome::Removed;
        let id = id.into();
        let event = ApplyEvent::Finished { id, outcome, freed };
        person.app.update(Msg::Apply(event));
    }
    let cache = "build_cache:records unused for 7 days or more@default";
    person
        .app
        .update(Msg::Apply(ApplyEvent::Started(cache.into())));
    person
}

#[test]
fn a_removal_at_work() {
    let mut person = start_removal();
    person.wait(std::time::Duration::from_secs(12));
    compare_every_size(person, "removing");
}

#[test]
fn a_removal_being_stopped() {
    let mut person = start_removal();
    person.press(KeyCode::Esc);
    compare(&mut person, "stopping", (100, 30));
}

#[test]
fn a_result_with_skipped_items() {
    let mut person = start_removal();
    person.app.update(Msg::Apply(ApplyEvent::Finished {
        id: "build_cache:records unused for 7 days or more@default".into(),
        outcome: Outcome::Skipped(
            "another engine answers at this address now, so nothing is removed from it. Scan again to see what it holds".into(),
        ),
        freed: Size::Exact(0),
    }));
    let report = Report {
        removed: 2,
        skipped: 1,
        freed: Size::Estimated(642_100_000),
        free_space_gain: Some(638_000_000),
        ..Report::default()
    };
    person.app.update(Msg::Applied(Ok(report)));
    compare_every_size(person, "result");
}

fn see_remote_engine() -> Person {
    let mut person = Person::open(Screen::Docker);
    let mut scanned = finish(list_objects(), vec![build_engine(false)]);
    scanned.findings.warnings = vec!["one engine is left out: it does not answer".into()];
    person.app.update(Msg::ScanDone(Tool::Docker, Ok(scanned)));
    person
}

#[test]
fn a_remote_engine_is_named() {
    compare_every_size(see_remote_engine(), "remote");
}

#[test]
fn a_remote_engine_is_named_in_red_on_every_page() {
    let mut person = see_remote_engine();
    let mut pages = 0;
    for code in [
        KeyCode::Char('m'),
        KeyCode::Enter,
        KeyCode::Enter,
        KeyCode::Enter,
    ] {
        for (width, height) in SIZES {
            person.resize(width, height);
            let buffer = person.draw();
            let screen = person.look();
            assert!(
                screen.contains("REMOTE Docker engine 'production'"),
                "{screen}"
            );
            let is_red = buffer
                .content
                .iter()
                .any(|cell| cell.symbol() == "R" && cell.fg == Color::Rgb(0xe1, 0x2a, 0x30));
            assert!(is_red, "{screen}");
            pages += 1;
        }
        person.resize(100, 30);
        person.press(code);
    }
    assert_eq!(pages, 16);
}

#[test]
fn a_list_without_colours_in_ascii() {
    let theme = choose_theme(|clues| {
        clues.is_colour_refused = true;
        clues.character_set = "C".into();
    });
    let mut person = Person::open_with(Screen::Purge, theme);
    let mut folders = list_folders();
    folders[1].label = "Zoé's 出力".into();
    person.finish_scan(Tool::Purge, folders);
    compare(&mut person, "ascii", (100, 30));
    assert!(person.look().is_ascii());
    let has_colour =
        |cell: &ratatui::buffer::Cell| cell.fg != Color::Reset || cell.bg != Color::Reset;
    assert!(!person.draw().content.iter().any(has_colour));
}

#[test]
fn the_help_and_the_details() {
    let mut person = Person::see_objects();
    person.go_to("image:shop/web:1");
    person.press(KeyCode::Right);
    compare(&mut person, "details", (70, 24));
    person.press(KeyCode::Esc);
    person.type_key('?');
    compare(&mut person, "help", (100, 50));
}
