use std::path::PathBuf;

use deepwash_core::model::{Risk, Size, Tool};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::person::Person;
use super::plans::{build_folder, leave_unticked, list_folders};
use crate::tui::message::{Effect, Message, Stage};

#[test]
fn space_ticks_and_unticks_the_item_at_the_cursor() {
    let mut person = Person::see_folders();
    person.go_to("shop-api/target");
    assert_eq!(person.list_ticked().len(), 3);
    person.type_key(' ');
    assert_eq!(person.list_ticked().len(), 4);
    person.type_key(' ');
    assert_eq!(person.list_ticked().len(), 3);
}

#[test]
fn a_never_ticks_data() {
    let mut person = Person::see_folders();
    person.type_key('a');
    let ticked = person.list_ticked();
    assert_eq!(ticked.len(), 5, "{ticked:?}");
    assert!(!ticked.iter().any(|id| id.contains(".terragrunt-cache")));
    assert!(person.read_notice().contains("1 may hold data"));
    person.type_key('n');
    assert!(person.list_ticked().is_empty());
    let mut objects = Person::see_objects();
    objects.type_key('a');
    assert!(objects.read_notice().contains("2 may hold data"));
}

#[test]
fn capital_k_keeps_and_lowercase_k_moves_up() {
    let mut person = Person::see_folders();
    person.press(KeyCode::Down);
    let second = person.name_item_at_cursor().to_string();
    assert!(person.type_key('k').is_empty());
    let first = person.name_item_at_cursor().to_string();
    assert_ne!(first, second);
    assert!(person.list_ticked().contains(&first.as_str()));

    let effects = person.type_key('K');
    let [Effect::Keep(path)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(path.to_str(), Some(first.as_str()));
    assert!(!person.list_ticked().contains(&first.as_str()));
    let screen = person.look();
    assert!(screen.contains("stays: you keep it"), "{screen}");
    assert!(!screen.contains("cannot be selected"), "{screen}");
    assert!(person.type_key(' ').is_empty());
    assert!(!person.list_ticked().contains(&first.as_str()));
    assert!(person.read_notice().contains("excluded"));
    person.type_key('a');
    assert!(!person.list_ticked().contains(&first.as_str()));
}

#[test]
fn keeping_an_inner_folder_says_that_the_outer_one_is_unticked() {
    let inner = build_folder("app", "target/inner", "x", Size::Exact(1), 90);
    let outer = build_folder("app", "target", "x", Size::Exact(5), 90);
    let mut person = Person::see(Tool::Purge, vec![outer, inner.clone()]);
    assert_eq!(person.list_ticked().len(), 2);
    person.go_to("target/inner");
    person.type_key('K');
    assert!(person.list_ticked().is_empty());
    assert!(
        person.read_notice().contains("1 other item"),
        "{}",
        person.read_notice()
    );
    let path = PathBuf::from(&inner.id);
    let config = PathBuf::from("/home/zoe/config.toml");
    person.app.update(Message::Kept(path, Ok(config)));
    let notice = person.read_notice();
    assert!(
        notice.contains("config.toml") && notice.contains("1 other item"),
        "{notice}"
    );
}

#[test]
fn a_kept_folder_says_where_it_was_written_or_why_not() {
    let mut person = Person::see_folders();
    let path = PathBuf::from("/home/zoe/x");
    let config = PathBuf::from("/home/zoe/config.toml");
    person.app.update(Message::Kept(path.clone(), Ok(config)));
    assert!(person.read_notice().contains("/home/zoe/config.toml"));
    person
        .app
        .update(Message::Kept(path, Err("the disk is full".into())));
    let notice = person.read_notice();
    assert!(notice.contains("the disk is full") && notice.contains("not in the keep list"));
}

#[test]
fn a_container_object_has_no_keep_list_and_the_screen_says_so() {
    let mut person = Person::see_objects();
    person.go_to("0ld0ld");
    let before = person.list_ticked().len();
    assert!(person.type_key('K').is_empty());
    assert_eq!(person.list_ticked().len(), before);
    assert!(person.read_notice().contains("folders only"));
}

#[test]
fn a_refused_tick_gives_its_reason() {
    let mut person = Person::see_objects();
    person.go_to("shop-api-1");
    person.type_key(' ');
    assert!(person.read_notice().contains("it is running"));
    person.go_to("shop-web-1");
    person.type_key(' ');
    person.go_to("image:shop/web:1");
    person.type_key(' ');
    assert!(person.read_notice().contains("before shop-web-1"));
    assert!(person.look().contains("before shop-web-1"));
}

#[test]
fn unticking_an_item_says_what_goes_with_it() {
    let mut person = Person::see_objects();
    person.go_to("image:shop/web:1");
    person.type_key(' ');
    assert!(person.list_ticked().iter().any(|id| id.contains("web:1")));
    person.go_to("shop-web-1");
    person.type_key(' ');
    assert!(!person.list_ticked().iter().any(|id| id.contains("web")));
    assert!(person.read_notice().contains("1 other item"));
}

#[test]
fn a_folder_that_holds_an_unticked_one_is_refused_with_the_name_of_that_one() {
    let inner = build_folder("app", "target/inner", "x", Size::Exact(1), 0);
    let inner = leave_unticked(inner, Risk::Data, "unique");
    let outer = build_folder("app", "target", "x", Size::Exact(5), 90);
    let mut person = Person::see(Tool::Purge, vec![outer, inner]);
    assert!(person.list_ticked().is_empty());
    let screen = person.look();
    assert!(screen.contains("which is not selected"), "{screen}");
    person.type_key(' ');
    assert!(person.read_notice().contains("target/inner"));
    assert!(person.list_ticked().is_empty());
}

#[test]
fn a_released_or_repeated_key_never_ticks() {
    let mut person = Person::see_folders();
    let before = person.list_ticked().len();
    for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
        for code in [KeyCode::Char(' '), KeyCode::Char('n'), KeyCode::Enter] {
            let mut key = KeyEvent::new(code, KeyModifiers::NONE);
            key.kind = kind;
            assert!(person.send_key(key).is_empty());
        }
    }
    assert_eq!(person.list_ticked().len(), before);
    assert_eq!(person.app.stage, Stage::List);
}

#[test]
fn a_letter_with_control_is_not_the_letter() {
    let mut person = Person::see_folders();
    let key = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
    person.send_key(key);
    assert_eq!(person.list_ticked().len(), 3);
}

#[test]
fn sorting_keeps_the_cursor_on_its_item() {
    let mut person = Person::see_folders();
    person.go_to(".venv");
    let wanted = person.name_item_at_cursor().to_string();
    let mut orders = Vec::new();
    for _ in 0..4 {
        person.type_key('s');
        assert_eq!(person.name_item_at_cursor(), wanted);
        let positions: Vec<usize> = person.list().view.iterate_positions().collect();
        assert_eq!(positions.len(), list_folders().len());
        orders.push(positions);
    }
    assert_eq!(orders[0][0], 0);
    assert_eq!(orders[1][0], 3);
    assert_eq!(orders[3], [0, 1, 2, 3, 4, 5, 6]);
}
