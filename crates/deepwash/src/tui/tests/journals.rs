use deepwash_core::journal::{History, ItemRecord, Outcome, RunRecord};
use deepwash_core::model::Size;

use super::person::Person;
use super::plans::{ONE_DAY, tell_opening};
use crate::tui::history::ReadHistory;
use crate::tui::message::{Message, Screen};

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
        rule: None,
        command: Vec::new(),
        variables_from_environment: Vec::new(),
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
    person.app.update(Message::HistoryRead(Ok(read)));
    person
}
