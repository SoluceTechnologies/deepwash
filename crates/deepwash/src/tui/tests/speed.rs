use std::time::{Duration, Instant};

use deepwash_core::model::{ScanEvent, Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{build_folder, finish};
use crate::tui::message::{Msg, Screen, Stage};

const COUNT: usize = if cfg!(debug_assertions) {
    2_000
} else {
    100_000
};
const ONE_FRAME: Duration = Duration::from_millis(16);

fn time(name: &str, limit: Duration, work: impl FnOnce()) {
    let started = Instant::now();
    work();
    let elapsed = started.elapsed();
    eprintln!("{name}: {:.2} ms", elapsed.as_secs_f64() * 1_000.0);
    let is_measured = !cfg!(debug_assertions);
    assert!(!is_measured || elapsed < limit, "{name}: {elapsed:?}");
}

#[test]
fn a_hundred_thousand_items_stay_quick() {
    let items: Vec<_> = (0..COUNT)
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
            .update(Msg::Scan(Tool::Purge, ScanEvent::Item(item)));
        slowest = slowest.max(started.elapsed());
    }
    eprintln!("slowest item: {:.2} ms", slowest.as_secs_f64() * 1_000.0);
    let scanned = finish(items, Vec::new());
    let generous = ONE_FRAME * 40;
    time("end of the scan", generous, || {
        person.app.update(Msg::ScanDone(Tool::Purge, Ok(scanned)));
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
        ("review", KeyCode::Enter, generous),
        ("scroll", KeyCode::End, ONE_FRAME),
        ("go on", KeyCode::Enter, ONE_FRAME),
        ("confirm", KeyCode::Enter, ONE_FRAME),
    ];
    for (name, code, limit) in steps {
        person.wait(Duration::from_secs(3));
        time(name, limit, || drop(person.press_now(code)));
        time("  draw", ONE_FRAME, || drop(person.draw()));
    }
    assert_eq!(person.app.stage, Stage::Progress);
}
