use std::time::Duration;

use deepwash_core::journal::{History, ItemRecord, Outcome, RunRecord};
use deepwash_core::model::Size;
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{ONE_DAY, tell_opening};
use crate::tui::history::ReadHistory;
use crate::tui::message::{Effect, Msg, Screen};

pub fn build_record(tool: &str, name: &str, outcome: Option<Outcome>, freed: Size) -> ItemRecord {
    let id = if tool == "docker" {
        format!("container:{name}@default")
    } else {
        format!("/home/zoe/Projects/{name}")
    };
    ItemRecord {
        target: id.clone(),
        id,
        tool: tool.into(),
        group: "shop".into(),
        label: name.into(),
        kind: String::new(),
        path: None,
        method: "delete".into(),
        time: tell_opening(),
        outcome,
        freed,
    }
}

pub fn build_run(days: u32, items: Vec<ItemRecord>) -> RunRecord {
    RunRecord {
        run: format!("run-{days}"),
        started: tell_opening() - ONE_DAY * days,
        items,
    }
}

pub fn build_history() -> History {
    let removed = Some(Outcome::Removed);
    let skipped = Some(Outcome::Skipped("a program runs in this project".into()));
    let failed = Some(Outcome::Failed(
        "'app' cannot be removed: permission denied. Check who owns it, then try again".into(),
    ));
    let nothing = Size::Exact(0);
    History {
        runs: vec![
            build_run(
                0,
                vec![
                    build_record(
                        "purge",
                        "shop-front/node_modules",
                        removed.clone(),
                        Size::Exact(1_240_000_000),
                    ),
                    build_record("purge", "shop-api/target", skipped, nothing),
                    build_record(
                        "purge",
                        "a/very/long/way/down/to/the/folder/of/an/old/game/that/nobody/plays/any/more/target",
                        removed.clone(),
                        Size::AtLeast(640_000_000),
                    ),
                    build_record("purge", "old-game/target", failed, nothing),
                    build_record("purge", "data-lab/.venv", None, Size::Unknown),
                ],
            ),
            build_run(
                12,
                vec![build_record(
                    "docker",
                    "shop-web-1",
                    removed.clone(),
                    Size::Exact(2_100_000),
                )],
            ),
            build_run(
                90,
                vec![build_record(
                    "purge",
                    "shop-front/.next",
                    removed,
                    Size::Exact(310_000_000),
                )],
            ),
        ],
        unreadable_lines: 2,
    }
}

pub fn see_history(history: History) -> Person {
    let mut person = Person::open(Screen::History);
    let read = ReadHistory::from(history);
    person.app.update(Msg::HistoryRead(Ok(read)));
    person
}

#[test]
fn the_history_is_read_when_its_page_opens_and_not_twice_at_once() {
    let mut person = Person::see_folders();
    assert!(matches!(person.type_key('4')[..], [Effect::ReadHistory]));
    assert!(person.look().contains("Reading the journal"));
    assert!(person.type_key('r').is_empty());
    let read = ReadHistory::from(History::default());
    person.app.update(Msg::HistoryRead(Ok(read)));
    assert!(person.look().contains("No removal was recorded yet."));
    assert!(matches!(person.type_key('r')[..], [Effect::ReadHistory]));
}

#[test]
fn a_run_tells_what_went_what_stayed_and_why() {
    let mut person = see_history(build_history());
    let screen = person.look();
    for expected in [
        "skipped 1, failed 1, not finished 1, removed",
        "2 lines of the journal could not be read",
        "docker",
    ] {
        assert!(screen.contains(expected), "{expected}\n{screen}");
    }
    person.press(KeyCode::Enter);
    let screen = person.look();
    for expected in [
        "removed  /home/zoe/Projects/shop-front/node_modules  1.2 GB",
        "skipped  /home/zoe/Projects/shop-api/target",
        "a program runs in this project",
        "failed   /home/zoe/Projects/old-game/target",
        "permission denied",
        "not finished  /home/zoe/Projects/data-lab/.venv",
        "part or all of it may be gone",
    ] {
        assert!(screen.contains(expected), "{expected}\n{screen}");
    }
    person.press(KeyCode::Esc);
    person.press(KeyCode::Down);
    person.press(KeyCode::Right);
    assert!(person.look().contains("shop-web-1"));
}

#[test]
fn a_journal_that_cannot_be_read_says_why() {
    let mut person = Person::open(Screen::History);
    let problem = Err("'journal.jsonl' cannot be read".into());
    person.app.update(Msg::HistoryRead(problem));
    assert!(person.look().contains("'journal.jsonl' cannot be read"));
    person.press(KeyCode::Enter);
    person.press(KeyCode::End);
}

#[test]
fn the_place_in_the_history_stays_when_it_is_read_again() {
    let mut person = see_history(build_history());
    person.press(KeyCode::Down);
    person.press(KeyCode::Enter);
    person.type_key('r');
    let mut newer = build_history();
    newer.runs.insert(0, build_run(1, Vec::new()));
    let read = ReadHistory::from(newer);
    person.app.update(Msg::HistoryRead(Ok(read)));
    assert!(person.look().contains("shop-web-1"));
    person.press(KeyCode::Esc);
    assert_eq!(person.app.history.cursor, 2);
    let read = ReadHistory::from(History::default());
    person.app.update(Msg::HistoryRead(Ok(read)));
    assert_eq!(person.app.history.cursor, 0);
}

#[test]
fn every_line_of_a_long_run_can_be_reached() {
    let reason = "a reason that needs several lines on a narrow screen ".repeat(4);
    let count = 60;
    let items = (0..count).map(|index| {
        let outcome = match index % 3 {
            0 => Some(Outcome::Skipped(format!("{reason}end-of-{index}."))),
            1 => None,
            _ => Some(Outcome::Removed),
        };
        build_record("purge", &format!("item-{index}."), outcome, Size::Exact(1))
    });
    let history = History {
        runs: vec![build_run(0, items.collect())],
        unreadable_lines: 0,
    };
    for (size, forward, back) in [
        ((60, 16), KeyCode::Down, KeyCode::Up),
        ((100, 30), KeyCode::PageDown, KeyCode::PageUp),
    ] {
        let mut person = see_history(history.clone());
        person.resize(size.0, size.1);
        person.press_now(KeyCode::Enter);
        let mut seen = String::new();
        let mut steps = 0;
        while person.look().contains("more below") {
            seen.push_str(&person.look());
            person.press_now(forward);
            steps += 1;
            assert!(steps < 1_000);
        }
        seen.push_str(&person.look());
        for index in 0..count {
            assert!(seen.contains(&format!("item-{index}.")), "{index}");
            let has_reason = index % 3 != 0 || seen.contains(&format!("end-of-{index}."));
            assert!(has_reason, "{index}");
        }
        let end = person.look();
        person.press_now(KeyCode::End);
        assert_eq!(person.look(), end);
        for _ in 0..steps {
            person.press_now(back);
        }
        assert!(person.look().contains("item-0."), "{}", person.look());
        let start = person.look();
        person.press_now(KeyCode::End);
        person.press_now(KeyCode::Home);
        assert_eq!(person.look(), start);
    }
}

#[test]
fn names_in_the_history_never_act_on_the_terminal() {
    let mut history = build_history();
    let hostile = "\u{1b}[2J\u{202e}\nforged";
    for run in &mut history.runs {
        for item in &mut run.items {
            item.id = hostile.into();
            item.tool = hostile.into();
            item.label = hostile.into();
            item.outcome = Some(Outcome::Failed(hostile.into()));
        }
    }
    let mut person = see_history(history);
    for _ in 0..2 {
        let screen = person.look();
        assert!(!screen.contains(['\u{1b}', '\u{202e}']), "{screen}");
        assert!(screen.contains("\u{fffd}[2J\u{fffd}"), "{screen}");
        assert!(!screen.lines().any(|line| line.starts_with("forged")));
        person.press(KeyCode::Enter);
    }
    let screen = person.look();
    let name = "failed   \u{fffd}[2J\u{fffd}\u{fffd}forged";
    assert!(screen.contains(name), "{screen}");
}

#[test]
fn a_click_opens_the_run_that_was_drawn_there() {
    let mut person = see_history(build_history());
    let drawn = person.look();
    let row = drawn
        .lines()
        .position(|line| line.contains("docker  ") && line.contains("removed"));
    person.click(60, u16::try_from(row.unwrap()).unwrap());
    assert_eq!(person.app.history.opened.map(|opened| opened.run), Some(1));
    person.wait(Duration::from_secs(1));
    person.click(60, 5);
    assert_eq!(person.app.history.opened.map(|opened| opened.run), Some(1));
}
