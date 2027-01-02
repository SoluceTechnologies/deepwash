use std::fmt::Write;
use std::fs;
use std::path::Path;

use deepwash_core::model::Tool;
use ratatui::buffer::{Buffer, Cell};
use ratatui::crossterm::event::KeyCode;
use ratatui::style::{Color, Modifier};

use super::application_samples::list_applications;
use super::explorations::{go_to, see_home, select};
use super::overviewing::tell_last_time;
use super::person::{Person, choose_theme};
use super::samples::{describe_laptop, see_state};
use super::task_items::see_the_tasks;
use crate::tui::message::Screen;
use crate::tui::view::measure;

const CELL: (f64, f64) = (8.4, 20.4);
const MARGIN: f64 = 12.0;
const BACKGROUND: &str = "#10191c";
const ORDINARY_TEXT: &str = "#d7dee0";
const FAINT_TEXT: &str = "#9aa5a8";

fn write_colour(colour: Color, ordinary: &str) -> String {
    match colour {
        Color::Reset => ordinary.into(),
        Color::Rgb(red, green, blue) => format!("#{red:02x}{green:02x}{blue:02x}"),
        other => panic!("no colour is known for {other:?}"),
    }
}

fn choose_colour(cell: &Cell) -> String {
    let is_faint = cell.modifier.contains(Modifier::DIM);
    let ordinary = if is_faint { FAINT_TEXT } else { ORDINARY_TEXT };
    write_colour(cell.fg, ordinary)
}

fn list_strokes(symbol: &str) -> Option<&'static [(f64, f64)]> {
    Some(match symbol {
        "─" => &[(0.0, 0.5), (1.0, 0.5)],
        "│" => &[(0.5, 0.0), (0.5, 1.0)],
        "┼" => &[(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)],
        "┬" => &[(0.0, 0.5), (1.0, 0.5), (0.5, 0.5), (0.5, 1.0)],
        "┴" => &[(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 0.5)],
        "├" => &[(0.5, 0.0), (0.5, 1.0), (0.5, 0.5), (1.0, 0.5)],
        "┤" => &[(0.5, 0.0), (0.5, 1.0), (0.0, 0.5), (0.5, 0.5)],
        _ => return None,
    })
}

fn draw_run(picture: &mut String, cells: &[Cell], (left, top): (f64, f64)) {
    let (first, width) = (&cells[0], cells.len() as f64 * CELL.0);
    let colour = choose_colour(first);
    let behind = write_colour(first.bg, BACKGROUND);
    if behind != BACKGROUND {
        let height = CELL.1;
        writeln!(picture, r#"<rect x="{left:.1}" y="{top:.1}" width="{width:.1}" height="{height}" fill="{behind}"/>"#).unwrap();
    }
    if let Some(strokes) = list_strokes(first.symbol()) {
        for index in 0..cells.len() {
            let start = left + index as f64 * CELL.0;
            let place =
                |(x, y): (f64, f64)| format!("{:.1} {:.1}", start + x * CELL.0, top + y * CELL.1);
            for ends in strokes.chunks(2) {
                let (from, to) = (place(ends[0]), place(ends[1]));
                writeln!(picture, r#"<path d="M{from}L{to}" stroke="{colour}"/>"#).unwrap();
            }
        }
        return;
    }
    let text: String = cells.iter().map(Cell::symbol).collect();
    let version = env!("CARGO_PKG_VERSION");
    let text = text.replace(version, &" ".repeat(version.len()));
    if text.trim().is_empty() {
        return;
    }
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    let is_bold = first.modifier.contains(Modifier::BOLD);
    let weight = if is_bold {
        r#" font-weight="bold""#
    } else {
        ""
    };
    let base = top + 13.5;
    writeln!(picture, r#"<text x="{left:.1}" y="{base:.1}" fill="{colour}"{weight} xml:space="preserve" textLength="{width:.1}">{text}</text>"#).unwrap();
}

fn look_alike(one: &Cell, other: &Cell) -> bool {
    let is_line = |cell: &Cell| list_strokes(cell.symbol()).is_some();
    let is_same_style = (one.fg, one.bg, one.modifier) == (other.fg, other.bg, other.modifier);
    let is_same_symbol = one.symbol() == other.symbol();
    is_same_style && (is_same_symbol || !(is_line(one) || is_line(other)))
}

fn draw_picture(buffer: &Buffer, title: &str) -> String {
    let (columns, rows) = (buffer.area.width, buffer.area.height);
    let width = f64::from(columns) * CELL.0 + 2.0 * MARGIN;
    let height = f64::from(rows) * CELL.1 + 2.0 * MARGIN;
    let mut picture = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0} {height:.0}" role="img" font-family="ui-monospace,Menlo,Consolas,'DejaVu Sans Mono',monospace" font-size="14"><title>{title}</title><rect width="100%" height="100%" rx="8" fill="{BACKGROUND}"/>"#
    );
    picture.push('\n');
    for (row, cells) in buffer.content.chunks(columns.into()).enumerate() {
        assert!(cells.iter().all(|cell| measure(cell.symbol()) == 1));
        let mut column = 0;
        for run in cells.chunk_by(look_alike) {
            let left = MARGIN + f64::from(column) * CELL.0;
            draw_run(&mut picture, run, (left, MARGIN + row as f64 * CELL.1));
            column += run.len() as u16;
        }
    }
    picture + "</svg>\n"
}

fn see_overview() -> Person {
    let mut person = Person::open(Screen::Overview);
    tell_last_time(&mut person);
    person.finish_every_scan();
    person
}

fn see_review() -> Person {
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    person
}

fn see_explorer() -> Person {
    let mut person = see_home();
    go_to(&mut person, "Music");
    select(&mut person);
    person
}

#[test]
#[ignore = "writes the pictures of the README, after a page has changed"]
fn write_the_pictures_of_the_readme() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs-public/pictures");
    let pages = [
        (
            ("overview", 18),
            "Overview: what each tool could free",
            see_overview(),
        ),
        (
            ("review", 16),
            "Review of the folders that go once they are confirmed",
            see_review(),
        ),
        (
            ("containers", 24),
            "List of containers, images, networks, volumes and build cache",
            Person::see_objects(),
        ),
        (
            ("uninstall", 24),
            "List of applications, with what one of them leaves behind below it",
            Person::see(Tool::Uninstall, list_applications()),
        ),
        (
            ("analyze", 20),
            "What fills the home folder, with one folder selected for the Trash",
            see_explorer(),
        ),
        (
            ("status", 30),
            "State of a laptop: health, processor, memory, disks and programs",
            see_state(describe_laptop()),
        ),
        (
            ("optimize", 30),
            "What this computer needs: one task that is useful now, and the reports",
            see_the_tasks(),
        ),
    ];
    for ((name, height), title, mut person) in pages {
        person.app.theme = choose_theme(|clues| clues.foreground_and_background = "15;0".into());
        person.resize(100, height);
        fs::write(
            folder.join(name).with_extension("svg"),
            draw_picture(&person.draw(), title),
        )
        .unwrap();
    }
}
