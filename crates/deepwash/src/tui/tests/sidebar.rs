use deepwash_core::model::{Size, Tool};

use super::objects::list_objects;
use super::overviewing::find_line;
use super::person::{Person, choose_theme};
use crate::tui::message::Screen;

#[test]
fn a_new_person_reads_what_protects_them_and_the_sidebar_gives_amounts() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    for (width, height) in [(140, 40), (100, 30), (70, 24), (60, 16)] {
        person.resize(width, height);
        find_line(
            &person,
            "Nothing is removed before you review and confirm it.",
        );
    }
    person.resize(100, 30);
    find_line(&person, "3 Docker      ~1.8 GB │");
    find_line(&person, "4 Purge      ≥ 2.2 GB │");
}

#[test]
fn a_long_total_never_touches_the_name_in_the_sidebar() {
    let in_ascii = || {
        choose_theme(|clues| {
            clues.is_colour_refused = true;
            clues.character_set = "C".into();
        })
    };
    let sizes = [(99_900_000_000, "99.9 GB"), (999_000_000_000, "999 GB")];
    for (bytes, written) in sizes {
        for theme in [choose_theme(|_| {}), in_ascii()] {
            let mut person = Person::open_with(Screen::Overview, theme);
            let mut items = list_objects();
            items.truncate(2);
            items[1].size = Size::AtLeast(bytes);
            person.finish_scan(Tool::Docker, items);
            let screen = person.look();
            let line = screen.lines().find(|line| line.contains("3 Docker"));
            let side: String = line.unwrap().chars().take(24).collect();
            assert!(side.contains("3 Docker ") && !side.contains('['), "{side}");
            assert!(side.trim_end().ends_with(written), "{side}");
        }
    }
}
