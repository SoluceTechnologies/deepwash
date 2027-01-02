use ratatui::crossterm::event::KeyCode;

use super::explorations::see_home;
use super::person::Person;
use super::recorded::compare;
use crate::tui::message::Stage;

const WHY: &str = "moving to the Recycle Bin is not available on Windows, because Windows may destroy a file that it said it would keep. Use the file manager for that";

fn see_home_without_a_trash() -> Person {
    let mut person = see_home();
    person.app.explorer.why_nothing_may_go = Some(WHY.into());
    person
}

#[test]
fn without_a_trash_the_page_says_so_at_once_and_offers_no_box() {
    let mut person = see_home_without_a_trash();
    for size in [(140, 40), (100, 30), (70, 24), (60, 16)] {
        compare(&mut person, "explorer_no_trash", size);
        let screen = person.look();
        assert!(screen.contains("Nothing can be selected here"), "{screen}");
        for wrong in ["[ ]", "[x]", "Space select", "emove", "for good"] {
            assert!(!screen.contains(wrong), "{wrong}: {screen}");
        }
    }
}

#[test]
fn without_a_trash_no_key_and_no_click_selects_or_sends_anything() {
    let mut person = see_home_without_a_trash();
    person.resize(140, 40);
    for code in [KeyCode::Char(' '), KeyCode::Char('d'), KeyCode::Delete] {
        assert!(person.press(code).is_empty());
        let notice = person.read_notice();
        assert!(notice.contains("not available on Windows"), "{notice}");
        assert_eq!(person.app.stage, Stage::List);
    }
    for line in 3..12 {
        assert!(person.click(28, line).is_empty());
    }
    let marks = &person.app.explorer.marks;
    assert!(marks.list_with_the_awaited().is_empty());
}
