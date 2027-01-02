use std::env;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use deepwash_core::journal::{History, Outcome};
use deepwash_core::model::{ScanEvent, Size, Target, Tool};
use deepwash_core::scan::EntryKind;
use ratatui::crossterm::event::KeyCode;

use super::caches::list_caches;
use super::explorations::{build_entry, build_listing, read_request, start_walk, tell};
use super::journals::{build_record, build_run};
use super::person::Person;
use super::plans::{build_folder, finish};
use crate::tui::explorer::ExplorerNews;
use crate::tui::history::ReadHistory;
use crate::tui::message::{Message, Screen, Stage};

const MEASURE: &str = "DEEPWASH_TEST_SPEED";
const ONE_FRAME: Duration = Duration::from_millis(16);

fn is_measured() -> bool {
    env::var_os(MEASURE).is_some()
}

fn time(name: &str, limit: Duration, work: impl FnOnce()) {
    let started = Instant::now();
    work();
    let elapsed = started.elapsed();
    eprintln!("{name}: {:.2} ms", elapsed.as_secs_f64() * 1_000.0);
    assert!(!is_measured() || elapsed < limit, "{name}: {elapsed:?}");
}

#[test]
fn a_hundred_thousand_items_stay_quick() {
    let count = if is_measured() { 100_000 } else { 2_000 };
    let items: Vec<_> = (0..count)
        .map(|index| {
            let project = format!("client-{}/project-{}", index % 50, index / 3);
            let name = ["target", "node_modules", ".venv"][index % 3];
            let bytes = u64::try_from(index * 1_000).unwrap();
            let days = u32::try_from(index % 40).unwrap();
            build_folder(
                &project,
                name,
                "Rust build output",
                Size::Exact(bytes),
                days,
            )
        })
        .collect();
    let mut person = Person::open(Screen::Purge);
    let mut slowest = Duration::ZERO;
    for item in items.clone() {
        let started = Instant::now();
        person
            .app
            .update(Message::Scan(Tool::Purge, ScanEvent::Item(item)));
        slowest = slowest.max(started.elapsed());
    }
    eprintln!("slowest item: {:.2} ms", slowest.as_secs_f64() * 1_000.0);
    let sizes = items.iter().map(|item| ScanEvent::Sized {
        id: item.id.clone(),
        size: item.size,
        last_used: item.last_used,
        preselected: item.preselected,
        added_reasons: Vec::new(),
    });
    let sizes: Vec<ScanEvent> = sizes.collect();
    time("every size", ONE_FRAME * 20, || {
        for size in sizes {
            person.app.update(Message::Scan(Tool::Purge, size));
        }
    });
    let scanned = finish(items, Vec::new());
    let generous = ONE_FRAME * 40;
    time("end of the scan", generous, || {
        person
            .app
            .update(Message::ScanDone(Tool::Purge, Ok(scanned)));
    });
    time("draw the list", ONE_FRAME, || drop(person.draw()));
    let steps = [
        ("tick", KeyCode::Char(' '), ONE_FRAME),
        ("down", KeyCode::Down, ONE_FRAME),
        ("page down", KeyCode::PageDown, ONE_FRAME),
        ("end", KeyCode::End, ONE_FRAME),
        ("untick", KeyCode::Char(' '), ONE_FRAME),
        ("sort by size", KeyCode::Char('s'), generous),
        ("sort by age", KeyCode::Char('s'), generous),
        ("sort by name", KeyCode::Char('s'), generous),
        ("sort by group", KeyCode::Char('s'), generous),
        ("all", KeyCode::Char('a'), generous),
        ("none", KeyCode::Char('n'), generous),
        ("all again", KeyCode::Char('a'), generous),
        ("open the filter", KeyCode::Char('/'), ONE_FRAME),
        ("filter a letter", KeyCode::Char('1'), generous),
        ("filter two letters", KeyCode::Char('2'), generous),
        ("clear the filter", KeyCode::Esc, generous),
        ("keep", KeyCode::Char('K'), generous),
        ("review", KeyCode::Enter, generous),
        ("scroll", KeyCode::End, ONE_FRAME),
        ("go on", KeyCode::Enter, generous),
        ("confirm", KeyCode::Enter, ONE_FRAME),
    ];
    for (name, code, limit) in steps {
        person.wait(Duration::from_secs(3));
        time(name, limit, || drop(person.press_now(code)));
        time("  draw", ONE_FRAME, || drop(person.draw()));
    }
    assert_eq!(person.app.stage, Stage::Progress);
}

#[test]
fn a_long_history_stays_quick() {
    let count = if is_measured() { 100_000 } else { 2_000 };
    let build_item = |index: usize| {
        let outcome = match index % 3 {
            0 => Outcome::Skipped("a program runs in this project. Close it first".into()),
            1 => Outcome::Failed("permission denied".into()),
            _ => Outcome::Removed,
        };
        let name = format!("client/project-{index}/target");
        build_record("purge", &name, Some(outcome), Size::Exact(5))
    };
    let build = || {
        let mut runs = vec![build_run(0, (0..count / 2).map(build_item).collect())];
        runs.extend(
            (1..501).map(|day| build_run(day, (0..count / 1_000).map(build_item).collect())),
        );
        ReadHistory::from(History {
            runs,
            unreadable_lines: 0,
        })
    };
    let mut person = Person::open(Screen::History);
    for name in ["first journal", "journal read again"] {
        let read = Ok(build());
        let mut effects = Vec::new();
        time(name, ONE_FRAME, || {
            effects = person.app.update(Message::HistoryRead(read));
        });
        assert_eq!(effects.len(), usize::from(name != "first journal"));
    }
    for (name, code) in [
        ("last run", KeyCode::End),
        ("first run", KeyCode::Home),
        ("open the run", KeyCode::Enter),
        ("page down in the run", KeyCode::PageDown),
        ("end of the run", KeyCode::End),
        ("page up in the run", KeyCode::PageUp),
        ("start of the run", KeyCode::Home),
    ] {
        time(name, ONE_FRAME, || drop(person.press_now(code)));
        time("  draw", ONE_FRAME, || drop(person.draw()));
    }
}

#[test]
fn a_folder_of_a_hundred_thousand_entries_stays_quick() {
    let count = if is_measured() { 100_000 } else { 2_000 };
    let build = |grown: u64| {
        let entries = (0..count).map(|index: u64| {
            let bytes = index * 7_919 % 1_000_003 + index * grown;
            let name = format!("Holiday picture number {index}.jpeg");
            let days = u32::try_from(index % 900).unwrap();
            build_entry(&name, EntryKind::File, Size::Exact(bytes), days)
        });
        entries.collect::<Vec<_>>()
    };
    let size = Size::Exact(1_000_000_000_000);
    let mut person = Person::open(Screen::Purge);
    let offered = (0..count).map(|index| {
        let project = format!("project-{index}");
        build_folder(&project, "target", "build", Size::Exact(1), 30)
    });
    person.finish_scan(Tool::Purge, offered.collect());
    person.open_page(Screen::Analyze);
    let effects = start_walk(&mut person);
    for (name, grown) in [("first listing", 0), ("grown listing", 1), ("once more", 2)] {
        let (request, folder) = read_request(&effects);
        let entries = build(grown);
        let listing = time_to_sort(|| build_listing(&folder, size, entries));
        time(name, ONE_FRAME, || {
            tell(&mut person, ExplorerNews::Opened { request, listing });
        });
        time("  draw", ONE_FRAME, || drop(person.draw()));
        person.press_now(KeyCode::Down);
    }
    for (name, code) in [
        ("select", KeyCode::Char(' ')),
        ("down", KeyCode::Down),
        ("end", KeyCode::End),
        ("page up", KeyCode::PageUp),
        ("sort by name", KeyCode::Char('s')),
        ("sort by age", KeyCode::Char('s')),
        ("sort by size", KeyCode::Char('s')),
        ("open the filter", KeyCode::Char('/')),
        ("filter a letter", KeyCode::Char('P')),
        ("filter two letters", KeyCode::Char('i')),
        ("filter away", KeyCode::Char('x')),
        ("erase", KeyCode::Backspace),
        ("clear the filter", KeyCode::Esc),
        ("copy", KeyCode::Char('c')),
        ("unselect", KeyCode::Char('n')),
    ] {
        time(name, ONE_FRAME, || drop(person.press_now(code)));
        time("  draw", ONE_FRAME, || drop(person.draw()));
    }
}

fn time_to_sort<Answer>(work: impl FnOnce() -> Answer) -> Answer {
    let mut answer = None;
    time("made by the thread", ONE_FRAME * 40, || {
        answer = Some(work())
    });
    answer.unwrap()
}

#[test]
fn a_list_of_300_caches_answers_a_key_in_16_ms() {
    let caches = list_caches().into_iter().cycle().take(300).enumerate();
    let caches = caches.map(|(index, mut item)| {
        item.id = format!("/home/zoe/.cache/made-up-{index}");
        item.label.clone_from(&item.id);
        if let Target::Path { path, .. } = &mut item.target {
            *path = PathBuf::from(&item.id);
        }
        item
    });
    let caches: Vec<_> = caches.collect();
    let mut person = Person::open(Screen::Overview);
    for item in caches.clone() {
        let found = ScanEvent::Item(item);
        person.app.update(Message::Scan(Tool::Clean, found));
    }
    let measure = |person: &mut Person, stage: &str, keys: &[KeyCode]| {
        for code in keys {
            person.wait(Duration::from_secs(3));
            let name = format!("{stage}, {code:?}");
            time(&name, ONE_FRAME, || {
                person.press_now(*code);
                drop(person.draw());
            });
        }
    };
    let moves = [KeyCode::Down, KeyCode::Up, KeyCode::Enter, KeyCode::End];
    measure(&mut person, "four scans", &moves);
    person.press(KeyCode::Esc);
    time("300 caches arrive", ONE_FRAME, || {
        person.finish_scan(Tool::Clean, caches);
        drop(person.draw());
    });
    let keys = ['a', 'n', 's', 's', 's', 's', '/', '-', '7'].map(KeyCode::Char);
    measure(&mut person, "300 caches", &moves);
    measure(&mut person, "300 caches", &keys);
    assert!(person.look().contains("made-up-77"), "{}", person.look());
}
