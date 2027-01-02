use deepwash_core::metrics::Part;
use deepwash_core::model::Tool;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use super::objects::list_objects;
use super::person::{Person, choose_theme};
use super::samples::{
    describe_computer_that_tells_little, describe_first_second, describe_full_computer,
    describe_laptop, judge, miss, see_state,
};
use crate::tui::message::{Effect, Message, Screen};
use crate::tui::view::lay_out_menu;

#[test]
fn the_state_is_read_only_while_its_page_is_open() {
    let mut person = Person::open(Screen::Overview);
    assert!(matches!(
        person.open_page(Screen::Status)[..],
        [Effect::StartWatching]
    ));
    assert!(person.look().contains("Reading the state of the computer"));
    assert!(person.open_page(Screen::Status).is_empty());
    let effects = person.open_page(Screen::Overview);
    assert!(matches!(effects.last(), Some(Effect::StopWatching)));
    let mut person = Person::open(Screen::Overview);
    person.open_page(Screen::Status);
    let effects = person.press(KeyCode::Esc);
    assert!(matches!(effects.last(), Some(Effect::StopWatching)));
}

#[test]
fn the_first_page_shows_what_is_known_and_waits_for_rates() {
    let person = see_state(describe_first_second());
    let screen = person.look();
    for expected in ["12.4 GB available", "150 GB free", "62 degrees", "81 %"] {
        assert!(screen.contains(expected), "{expected}\n{screen}");
    }
    assert_eq!(
        screen.matches("with the next sample").count(),
        2,
        "{screen}"
    );
    for wrong in ["0 %\n", " 0 %", "0 B/s", "not available", "Not available"] {
        assert!(!screen.contains(wrong), "{wrong}\n{screen}");
    }
    assert!(screen.contains("Not checked: processor use"), "{screen}");
}

#[test]
fn not_available_is_written_and_never_0() {
    let mut person = see_state(describe_computer_that_tells_little());
    let screen = person.look();
    let expected = "Not available: load average, swap use, disk activity,";
    assert!(screen.contains(expected), "{screen}");
    assert_eq!(screen.matches("ot available").count(), 1, "{screen}");
    for wrong in ["0 B", " 0 %", "0 degrees", "Sensors and battery", "Swap"] {
        assert!(!screen.contains(wrong), "{wrong}\n{screen}");
    }
    person.press(KeyCode::Right);
    let screen = person.look();
    assert!(screen.contains("swap use: Deepwash cannot read the page file"));
    let mut snapshot = describe_laptop();
    snapshot.memory = deepwash_core::metrics::Memory::default();
    snapshot.disks.clear();
    snapshot.missing = [Part::Memory, Part::Disks]
        .map(|part| miss(part, "it cannot be read", true))
        .into();
    let screen = see_state(snapshot).look();
    assert_eq!(screen.matches("not available").count(), 2, "{screen}");
    assert!(screen.contains("Not available: memory, disks"), "{screen}");
}

#[test]
fn a_part_that_failed_beside_others_is_told_and_one_that_rests_is_not() {
    let mut snapshot = describe_laptop();
    snapshot.missing = vec![
        miss(Part::Temperatures, "a chip does not answer", true),
        miss(Part::Graphics, "a card is asleep", false),
    ];
    let screen = see_state(snapshot).look();
    assert!(screen.contains("Partly read: temperatures"), "{screen}");
    assert!(!screen.contains("read: temperatures, graphics"), "{screen}");
    assert!(screen.contains("Not checked: temperatures"), "{screen}");
}

#[test]
fn the_title_has_the_score_and_its_weightiest_reason() {
    let person = see_state(describe_laptop());
    let calm = person.look();
    assert!(calm.contains("Status  100 of 100  nothing costs points"));
    assert!(calm.contains("started 4 days 1 h ago"), "{calm}");
    let mut person = see_state(describe_full_computer());
    let screen = person.look();
    assert!(screen.contains("Status  25 of 100  the disk"), "{screen}");
    assert!(screen.contains("has only 700 MB free"), "{screen}");
    assert!(screen.contains("2 more reasons"), "{screen}");
    assert!(screen.contains("on a server, not asked"), "{screen}");
    person.press(KeyCode::Enter);
    let screen = person.look();
    for expected in [
        "costs 40 points: the disk '/home/zoe/Videos' has only 700 MB free",
        "costs 25 points: the sensor 'processor' is at 104 degrees",
        "costs 10 points: 12 % of the memory is available",
    ] {
        assert!(screen.contains(expected), "{expected}\n{screen}");
    }
}

#[test]
fn only_what_costs_points_has_a_colour_and_a_word() {
    let palette = choose_theme(|_| {}).palette;
    let warning = [palette.danger.fg, palette.size.fg].map(Option::unwrap);
    let count_coloured = |person: &Person| {
        let buffer = person.draw();
        let is_a_warning = |colour: Color| warning.contains(&colour);
        let cells = buffer.content.iter();
        cells
            .filter(|cell| is_a_warning(cell.fg) && cell.symbol() != " ")
            .count()
    };
    assert_eq!(count_coloured(&see_state(describe_laptop())), 0);
    let person = see_state(describe_full_computer());
    assert!(count_coloured(&person) > 0);
    let screen = person.look();
    for (place, points) in [("~/Videos", 40), ("Hottest", 25)] {
        let after = screen.split_once(place).unwrap().1;
        let found = after.find(&format!("! costs {points} points"));
        assert!(found.is_some(), "{place}\n{screen}");
    }
    assert_eq!(screen.matches("! costs").count(), 3, "{screen}");
}

#[test]
fn no_key_of_this_page_changes_anything() {
    let mut person = see_state(describe_laptop());
    person.resize(70, 24);
    for letter in "aynKgmtovcsrjk /".chars() {
        assert!(person.type_key(letter).is_empty(), "{letter}");
        assert_eq!(person.app.screen, Screen::Status);
        assert!(person.app.removal.is_none());
    }
}

#[test]
fn every_line_can_be_reached_in_a_low_window() {
    let mut person = see_state(describe_full_computer());
    person.resize(60, 16);
    let mut seen = person.look();
    assert!(seen.contains("more below"), "{seen}");
    for _ in 0..40 {
        person.press_now(KeyCode::Down);
        seen.push_str(&person.look());
    }
    for expected in ["Processor", "Hottest", "Battery", "browser", "terminal"] {
        assert!(seen.contains(expected), "{expected}");
    }
    assert!(!person.look().contains("more below"));
    let end = person.look();
    person.press_now(KeyCode::Down);
    assert_eq!(person.look(), end);
    person.press_now(KeyCode::Home);
    assert!(person.look().contains("Processor"));
}

#[test]
fn names_of_the_system_never_act_on_the_terminal() {
    let hostile = "\u{1b}[2J\u{202e}\nforged";
    let mut snapshot = describe_laptop();
    snapshot.disks[0].place = hostile.into();
    snapshot.sensors.temperatures[0].name = hostile.into();
    snapshot.graphics[0].name = hostile.into();
    snapshot.programs.as_mut().unwrap()[0].name = hostile.into();
    snapshot.missing = vec![miss(Part::Load, hostile, true)];
    let mut person = see_state(snapshot);
    for _ in 0..2 {
        let screen = person.look();
        assert!(!screen.contains(['\u{1b}', '\u{202e}']), "{screen}");
        assert!(!screen.lines().any(|line| line.starts_with("forged")));
        person.press(KeyCode::Right);
    }
}

#[test]
fn what_the_engines_hold_comes_from_the_last_scan_of_the_session() {
    let calm = see_state(describe_laptop()).look();
    assert!(!calm.contains("Container engines"), "{calm}");
    let mut person = Person::open(Screen::Overview);
    person.finish_scan(Tool::Docker, list_objects());
    person.open_page(Screen::Status);
    let sample = judge(describe_laptop());
    person.app.update(Message::Sampled(sample));
    let screen = person.look();
    assert!(screen.contains("Container engines"), "{screen}");
    assert!(screen.contains("6 items at the last scan"), "{screen}");
}

#[test]
fn the_menu_shows_every_name_while_they_fit_and_numbers_otherwise() {
    let names = [
        "Overview",
        "Clean",
        "Docker",
        "Purge",
        "Installer",
        "Analyze",
        "Status",
        "History",
    ];
    let measure = |(start, entries): &(String, Vec<String>)| -> usize {
        start.len() + entries.iter().map(String::len).sum::<usize>()
    };
    for open in 0..names.len() {
        for (room, start) in [(88, " ~ "), (87, ""), (80, ""), (79, "")] {
            let menu = lay_out_menu(" ~ ", &names, open, room);
            assert!(measure(&menu) <= room, "{menu:?}");
            assert_eq!(menu.0, start);
            let mut entries = names.iter().zip(&menu.1);
            assert!(entries.all(|(name, entry)| entry.contains(name)));
        }
        for room in [60, 70, 78] {
            let (start, entries) = lay_out_menu(" ~ ", &names, open, room);
            assert_eq!(start, " ~ ");
            assert!(entries[open].contains(names[open]));
            let others = entries.iter().enumerate();
            for (index, entry) in others.filter(|(index, _)| *index != open) {
                assert_eq!(*entry, format!(" {} ", index + 1));
            }
            assert!(measure(&(start, entries)) <= room);
        }
    }
    let (_, menu) = lay_out_menu(" ~ ", &names[..6], 4, 50);
    assert_eq!(menu.concat(), " 1  2  3  4 [5 Installer] 6 ");
}
