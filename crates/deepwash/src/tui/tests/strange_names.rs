use deepwash_core::model::{Item, Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::build_folder;

const SIZE: &str = "123 MB";

fn build_strange_folders() -> Vec<Item> {
    let names = [
        "a".repeat(4_000),
        "出力フォルダー".repeat(60),
        "e\u{301}\u{302}\u{303}".repeat(200),
        "👨‍👩‍👧‍👦🏳️‍🌈".repeat(50),
        "one\nline\r\u{1b}[2J\u{202e}gnp".into(),
        "\u{200b}\u{200d}".into(),
        String::new(),
        "عربي עברית".repeat(20),
    ];
    let folders = names.iter().enumerate().map(|(index, name)| {
        let mut folder = build_folder(
            "app",
            name,
            "Rust build output",
            Size::Exact(123_000_000),
            30,
        );
        folder.group = format!("{name}/{index}");
        folder.id = format!("{index}-{name}");
        folder
    });
    folders.collect()
}

#[test]
fn no_name_breaks_a_line_or_hides_a_size() {
    let mut person = Person::see(Tool::Purge, build_strange_folders());
    for (width, height) in [(60, 40), (75, 40), (90, 40), (140, 60)] {
        for _ in 0..4 {
            person.resize(width, height);
            let screen = person.look();
            let panels = screen.lines().map(|line| {
                let sides = line.split_once('│');
                sides.map_or(line, |(_, panel)| panel)
            });
            let rows = panels.filter(|line| line.contains("[x]"));
            let rows: Vec<&str> = rows.collect();
            assert_eq!(rows.len(), 8, "{screen}");
            assert!(rows.iter().all(|row| row.contains(SIZE)), "{screen}");
            let is_cleaned = |row: &&&str| row.contains("one\u{fffd}line\u{fffd}\u{fffd}[2J");
            assert_eq!(rows.iter().filter(is_cleaned).count(), 1, "{screen}");
            assert!(!screen.contains(['\u{1b}', '\r', '\u{202e}']));
            person.type_key('s');
        }
    }
}

#[test]
fn a_long_path_is_cut_in_the_middle_and_whole_in_the_details() {
    let name = format!("start-{}-end", "x".repeat(150));
    let folder = build_folder("app", &name, "Rust build output", Size::Exact(1), 30);
    let mut person = Person::see(Tool::Purge, vec![folder.clone()]);
    let screen = person.look();
    let row = screen.lines().find(|line| line.contains("[x]")).unwrap();
    assert!(
        row.contains("start-x") && row.contains("…") && row.contains("x-end"),
        "{row}"
    );
    person.press(KeyCode::Right);
    let screen = person.look();
    let written: String = screen
        .lines()
        .skip(2)
        .filter_map(|line| line.split_once('│'))
        .map(|(_, line)| line.trim())
        .collect();
    assert!(written.contains(&folder.id), "{screen}");
}
