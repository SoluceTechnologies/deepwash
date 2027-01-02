use deepwash_core::model::{DockerKind, Item, Risk, Size, Tool, Weight, WhyNotTicked};
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use super::caches::list_caches;
use super::installers::list_installers;
use super::objects::{build_object, list_objects};
use super::person::{Person, choose_theme};
use super::plans::{build_folder, leave_unticked, list_folders};
use crate::tui::message::Screen;

const WORDS_OF_THE_TEXT_OUTPUT: [&str; 2] = ["estimated ", "at least "];

fn read_last_line(person: &Person) -> String {
    let screen = person.look();
    let line = screen.trim_end().lines().last().unwrap_or_default();
    line.rsplit('│').next().unwrap_or_default().trim().into()
}

fn find_row(person: &Person, label: &str) -> String {
    let screen = person.look();
    let mut rows = screen.lines().filter(|line| line.contains('['));
    let row = rows.find(|row| row.contains(label)).unwrap_or_default();
    row.trim_end().into()
}

fn see_costly_object(kind: DockerKind) -> Person {
    let object = build_object(kind, "made-up", Size::Exact(9));
    let object = leave_unticked(object, Risk::Costly, "a reason");
    Person::see(Tool::Docker, vec![object])
}

#[test]
fn a_row_says_in_plain_words_what_stands_against_its_item() {
    let person = Person::see_folders();
    let environment = find_row(&person, ".venv");
    assert!(
        environment.ends_with("Python environment slow to rebuild"),
        "{environment}"
    );
    assert!(find_row(&person, ".terragrunt-cache").ends_with("may be unique"));
}

#[test]
fn a_row_says_why_its_item_is_not_available() {
    for (tool, items, label, expected) in [
        (Tool::Purge, list_folders(), "assets/node_modules", "kept"),
        (Tool::Clean, list_caches(), "Slack/Cache", "in use"),
        (Tool::Installer, list_installers(), "Painter", "in use"),
        (Tool::Docker, list_objects(), "shop-api-1", "running"),
    ] {
        let mut person = Person::see(tool, items);
        for (width, height) in [(140, 40), (100, 30), (60, 16)] {
            person.resize(width, height);
            person.go_to(label);
            let row = find_row(&person, label);
            assert!(row.ends_with(expected), "{row}");
            assert_eq!(row.matches(expected).count(), 1, "{row}");
            assert!(!row.contains("not available"), "{row}");
        }
        person.press(KeyCode::Right);
        assert!(person.look().contains("not available: "));
    }
}

fn find_colour_of_the_hint(person: &mut Person, hint: &str) -> Color {
    let buffer = person.draw();
    let area = buffer.area;
    let mut lines = (0..area.height).map(|line| {
        let cells = (0..area.width).map(move |column| (column, line));
        cells.collect::<Vec<_>>()
    });
    let read = |cells: &Vec<(u16, u16)>| -> String {
        cells.iter().map(|cell| buffer[*cell].symbol()).collect()
    };
    let line = lines.find(|cells| read(cells).trim_end().ends_with(hint));
    let line = line.unwrap();
    let last = line
        .iter()
        .rev()
        .find(|cell| buffer[**cell].symbol() != " ");
    buffer[*last.unwrap()].fg
}

#[test]
fn red_is_kept_for_what_may_exist_nowhere_else() {
    let colours = [Weight::OnlyCopy, Weight::Lasting].map(|weight| {
        let mut image = build_object(DockerKind::Image, "app:1", Size::Exact(9));
        image.risk = Risk::Data;
        image.preselected = false;
        image.reasons_not_ticked = vec![WhyNotTicked::new("a reason", weight)];
        let first = build_object(DockerKind::Image, "first", Size::Exact(9));
        let mut person = Person::see(Tool::Docker, vec![first, image]);
        find_colour_of_the_hint(&mut person, "may be unique")
    });
    let palette = choose_theme(|_| {}).palette;
    assert_eq!(Some(colours[0]), palette.danger.fg);
    assert_eq!(Some(colours[1]), palette.size.fg);
}

#[test]
fn an_object_that_loses_something_never_says_only_that_it_is_slow() {
    for (kind, expected) in [
        (DockerKind::Container, "loses its files"),
        (DockerKind::Network, "loses settings"),
        (DockerKind::Image, "slow to rebuild"),
    ] {
        let person = see_costly_object(kind);
        let row = find_row(&person, "made-up");
        assert!(row.ends_with(expected), "{row}");
    }
}

#[test]
fn the_state_of_every_container_stands_in_one_column() {
    let long_name = build_object(DockerKind::Container, "shop-worker-1", Size::Exact(9));
    let short_name = build_object(DockerKind::Container, "shop-db-1", Size::Exact(9));
    let containers = [(long_name, Risk::Costly), (short_name, Risk::Data)];
    let containers = containers.map(|(mut container, risk)| {
        container.details = vec![("State".into(), "stopped".into())];
        leave_unticked(container, risk, "a reason")
    });
    let person = Person::see(Tool::Docker, containers.to_vec());
    let places = ["shop-worker-1", "shop-db-1"].map(|name| {
        let row = find_row(&person, name);
        let (before, _) = row.split_once("stopped").unwrap();
        before.chars().count()
    });
    assert_eq!(places[0], places[1], "{}", person.look());
}

#[test]
fn filter_and_sort_are_in_the_footer_of_an_ordinary_terminal() {
    let person = Person::see_folders();
    let footer = read_last_line(&person);
    for hint in ["/ filter", "s sort", "a/n all/none", "? help", "q quit"] {
        assert!(footer.contains(hint), "{hint}: {footer}");
    }
}

#[test]
fn the_footer_names_the_details_first_when_they_are_not_on_the_page() {
    let mut person = Person::see_folders();
    for (width, height) in [(60, 16), (70, 16), (80, 19), (100, 18), (140, 18)] {
        person.resize(width, height);
        assert!(!person.look().contains("─ node_modules ─"), "{width}");
        assert!(read_last_line(&person).contains("→ details"), "{width}");
    }
    person.resize(70, 24);
    assert!(person.look().contains("─ node_modules ─"));
    assert!(read_last_line(&person).contains("s sort"));
}

#[test]
fn one_more_item_is_told_in_the_singular() {
    let mut folder = build_folder("app", ".venv", "x", Size::Exact(9), 41);
    folder = leave_unticked(folder, Risk::Costly, "a reason");
    let mut person = Person::see(Tool::Purge, vec![folder]);
    person.type_key('a');
    let notice = person.read_notice();
    assert!(notice.contains("Selected 1 more item."), "{notice}");
    assert!(notice.contains("1 of them was not selected"), "{notice}");
}

#[test]
fn the_home_folder_is_short_in_titles_and_whole_in_the_details() {
    let mut person = Person::see_folders();
    let screen = person.look();
    assert!(screen.contains("│ ~/Projects/shop-front"), "{screen}");
    let whole = "/home/zoe/Projects/shop-front/node_modules";
    assert!(screen.contains(whole), "{screen}");
    person.press(KeyCode::Enter);
    assert!(person.look().contains("│ ~/Projects/shop-front"));
}

#[test]
fn only_what_is_inside_the_home_folder_is_short() {
    for (group, expected) in [
        ("/home/zoe", "│ ~"),
        ("/home/zoe-old/app", "│ /home/zoe-old/app"),
        ("/srv/home/zoe/app", "│ /srv/home/zoe/app"),
    ] {
        let mut folder = build_folder("app", "target", "x", Size::Exact(9), 41);
        folder.group = group.into();
        let person = Person::see(Tool::Purge, vec![folder]);
        let screen = person.look();
        let mut lines = screen.lines().map(str::trim_end);
        assert!(lines.any(|line| line.ends_with(expected)), "{screen}");
    }
}

#[test]
fn the_filter_understands_the_path_as_it_is_shown() {
    let mut person = Person::see_folders();
    for letter in "/~/Projects/data".chars() {
        person.type_key(letter);
    }
    assert!(person.look().contains("2 of 7 shown"), "{}", person.look());
}

#[test]
fn the_reason_comes_first_and_the_identifier_last_in_the_details() {
    let mut person = Person::see_objects();
    person.go_to("volume:shop_data");
    let screen = person.look();
    let places = [
        "not selected: it may hold data",
        "480 MB\n",
        "volume:shop_data@default",
    ];
    let (_, details) = screen.split_once("─ shop_data ─").unwrap();
    let details: Vec<&str> = details.lines().map(str::trim_end).collect();
    let details = details.join("\n");
    let places = places.map(|text| details.find(text));
    assert!(places.iter().all(Option::is_some), "{screen}");
    assert!(places.is_sorted(), "{screen}");
}

fn walk_to_the_question(person: &mut Person) -> Vec<String> {
    let mut pages = vec![person.look()];
    for _ in 0..2 {
        person.press(KeyCode::Enter);
        pages.push(person.look());
    }
    pages
}

#[test]
fn sizes_are_written_with_signs_on_every_page() {
    for mut person in [Person::see_folders(), Person::see_objects()] {
        for page in walk_to_the_question(&mut person) {
            for word in WORDS_OF_THE_TEXT_OUTPUT {
                assert!(!page.contains(word), "{word}\n{page}");
            }
        }
    }
}

#[test]
fn signs_of_sizes_have_a_form_in_ascii() {
    let theme = choose_theme(|clues| {
        clues.is_colour_refused = true;
        clues.character_set = "C".into();
    });
    let mut person = Person::open_with(Screen::Purge, theme);
    let folders: Vec<Item> = list_folders();
    person.finish_scan(Tool::Purge, folders);
    for page in walk_to_the_question(&mut person) {
        assert!(page.is_ascii(), "{page}");
        assert!(page.contains(">= 2.2 GB"), "{page}");
    }
}
