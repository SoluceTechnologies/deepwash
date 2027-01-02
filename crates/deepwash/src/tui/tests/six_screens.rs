use deepwash_core::model::Tool;
use ratatui::crossterm::event::KeyCode;

use super::overviewing::tell_last_time;
use super::person::Person;
use crate::out::words::name_tool;
use crate::tui::message::Screen;

#[test]
fn six_screens_fit_at_60_by_16() {
    let mut person = Person::open(Screen::Overview);
    tell_last_time(&mut person);
    person.finish_every_scan_with_a_warning();
    person.resize(60, 16);
    for _ in Tool::OFFERED {
        let page = person.look();
        let pointed = name_tool(person.app.overview.pointed);
        let rows = page
            .lines()
            .skip_while(|line| !line.contains(&format!("› {pointed}")));
        let facts = rows.take(3).collect::<Vec<_>>().join("\n");
        assert!(
            facts.contains("could be freed") && facts.contains("selected"),
            "{page}"
        );
        person.press(KeyCode::Down);
    }
    let screens = Screen::ALL
        .into_iter()
        .filter(|screen| *screen != Screen::Overview);
    assert_eq!(screens.clone().count(), 6);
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
        for other in 1..=Screen::ALL.len() {
            assert!(menu.contains(&other.to_string()), "{other}: {page}");
        }
    }
}
