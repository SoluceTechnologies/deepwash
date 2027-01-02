use deepwash_core::model::Tool;
use ratatui::crossterm::event::KeyCode;

use super::overviewing::tell_last_time;
use super::person::Person;
use crate::out::words::name_tool;
use crate::tui::message::Screen;

#[test]
fn every_screen_fits_at_60_by_16() {
    let mut person = Person::open(Screen::Overview);
    tell_last_time(&mut person);
    person.finish_every_scan_with_a_warning();
    person.resize(60, 16);
    for _ in Tool::IN_THE_OVERVIEW {
        let page = person.look();
        let pointed = name_tool(person.app.overview.pointed);
        for tool in Tool::IN_THE_OVERVIEW {
            let mut lines = page.lines().map(|line| line.trim_start_matches(['›', ' ']));
            let row = lines.find(|line| line.starts_with(name_tool(*tool)));
            assert!(row.is_some_and(|row| row.ends_with("items")), "{page}");
        }
        assert!(page.contains(&format!("› {pointed}")), "{page}");
        person.press(KeyCode::Down);
    }
    let screens = Screen::ALL
        .into_iter()
        .filter(|screen| *screen != Screen::Overview);
    assert_eq!(screens.clone().count(), 9);
    for screen in screens {
        person.open_page(screen);
        let page = person.look();
        let lines: Vec<&str> = page.lines().collect();
        let number = screen.find_number().unwrap();
        let (menu, title, footer) = (lines[0], lines[1], lines[15]);
        assert!(
            menu.contains(&format!("[{number} {}]", screen.name())),
            "{page}"
        );
        assert!(title.trim_start().starts_with(screen.name()), "{page}");
        assert!(
            footer.contains("? help") && footer.contains("q quit"),
            "{page}"
        );
        for other in 0..Screen::ALL.len() {
            assert!(menu.contains(&other.to_string()), "{other}: {page}");
        }
    }
}
