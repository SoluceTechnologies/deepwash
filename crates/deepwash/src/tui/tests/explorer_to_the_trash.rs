use std::path::Path;

use deepwash_core::model::{Method, Risk, Size, Target, Tool};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, ROOT, answer, build_listing, finish_walk, go_to, judge, list_home, read_question, refresh,
    see_home, select, tell,
};
use super::removing::read_approved;
use crate::commands::Allowed;
use crate::tui::explorer::ExplorerNews;
use crate::tui::message::Stage;

#[test]
fn nothing_shows_as_selected_before_the_gate_has_answered() {
    let mut person = see_home();
    let mark = read_question(&person.type_key(' '));
    assert_eq!(mark.path, Path::new(ROOT).join("Videos"));
    assert_eq!((mark.size, mark.files), (Size::Exact(212 * GB), 212_000));
    let screen = person.look();
    assert!(screen.contains("[?]"), "{screen}");
    assert!(
        !screen.contains("[x]") && !screen.contains("selected,"),
        "{screen}"
    );
    assert!(screen.contains("checks whether it may go"), "{screen}");
    person.type_key('d');
    assert_eq!(person.app.stage, Stage::List);
    assert!(person.read_notice().contains("still checks"));
    judge(&mut person, mark, None);
    let screen = person.look();
    assert!(
        screen.contains("[x]") && !screen.contains("[?]"),
        "{screen}"
    );
    assert!(screen.contains("1 item selected, 212 GB"), "{screen}");
}

#[test]
fn what_the_gate_refuses_is_never_selected_and_says_why() {
    let mut person = see_home();
    go_to(&mut person, "Documents");
    let refusal = "'/home/zoe/Documents' is in your keep list";
    let mark = read_question(&person.type_key(' '));
    judge(&mut person, mark.clone(), Some(refusal));
    assert_eq!(person.app.explorer.marks.count(), 0);
    let notice = person.read_notice();
    assert!(
        notice.contains("'Documents' cannot be selected"),
        "{notice}"
    );
    assert!(
        notice.contains("'/home/zoe/Documents' is in your keep list"),
        "{notice}"
    );
    person.press(KeyCode::Up);
    person.press(KeyCode::Down);
    let screen = person.look();
    assert!(
        screen.contains("[-]") && !screen.contains("[x]"),
        "{screen}"
    );
    assert!(screen.contains("is in your keep list"), "{screen}");
    person.type_key('d');
    assert_eq!(person.app.stage, Stage::List);
    assert!(person.read_notice().contains("Nothing is selected"));
    assert_eq!(read_question(&person.type_key(' ')), mark);
}

#[test]
fn an_answer_counts_only_for_the_very_mark_that_was_asked_about() {
    let mut person = see_home();
    let mark = read_question(&person.type_key(' '));
    assert!(person.type_key(' ').is_empty());
    judge(&mut person, mark.clone(), None);
    assert_eq!(person.app.explorer.marks.count(), 0);

    assert_eq!(read_question(&person.type_key(' ')), mark);
    let mut entries = list_home(0);
    entries[0].imprint += 1;
    refresh(&mut person, entries);
    assert!(person.read_notice().contains("No longer selected"));
    judge(&mut person, mark.clone(), None);
    assert_eq!(person.app.explorer.marks.count(), 0);

    let changed = read_question(&person.type_key(' '));
    assert_ne!(changed, mark);
    judge(&mut person, mark, None);
    assert_eq!(person.app.explorer.marks.count(), 0);
    judge(&mut person, changed, None);
    assert_eq!(person.app.explorer.marks.count(), 1);
}

#[test]
fn the_same_mark_is_never_asked_about_twice_at_once() {
    let mut person = see_home();
    let mark = read_question(&person.type_key(' '));
    for _ in 0..4 {
        assert!(person.type_key(' ').is_empty());
    }
    assert!(person.look().contains("[?]"), "{}", person.look());
    person.type_key('n');
    assert!(person.type_key(' ').is_empty());
    judge(&mut person, mark.clone(), None);
    assert_eq!(person.app.explorer.marks.count(), 1);
    person.type_key('n');
    assert_eq!(read_question(&person.type_key(' ')), mark);
}

#[test]
fn a_gate_that_waits_says_for_what() {
    let mut person = see_home();
    person.type_key(' ');
    tell(&mut person, ExplorerNews::GateWaits);
    let notice = person.read_notice();
    assert!(
        notice.contains("Waiting for the protected folders"),
        "{notice}"
    );
    assert!(person.look().contains("[?]"), "{}", person.look());
}

#[test]
fn the_sentence_about_waiting_goes_away_with_the_answer() {
    for is_the_gate in [true, false] {
        let mut person = see_home();
        let mark = read_question(&person.type_key(' '));
        if is_the_gate {
            tell(&mut person, ExplorerNews::GateWaits);
        } else {
            person.type_key('d');
        }
        assert!(!person.read_notice().is_empty());
        judge(&mut person, mark, None);
        assert_eq!(person.read_notice(), "");
    }
}

#[test]
fn the_review_says_what_goes_along_with_a_repository() {
    for holds_a_repository in [true, false] {
        let mut person = see_home();
        let mark = Box::new(read_question(&person.type_key(' ')));
        let answer = Ok(Allowed { holds_a_repository });
        tell(&mut person, ExplorerNews::Judged { mark, answer });
        person.type_key('d');
        let screen = person.look();
        let is_told = screen.contains("Commits that were never pushed, stashes and files");
        assert_eq!(is_told, holds_a_repository, "{screen}");
    }
}

#[test]
fn a_key_does_not_count_when_the_entry_at_its_row_is_not_the_one_that_was_drawn() {
    let mut person = see_home();
    person.type_key('r');
    let effects = finish_walk(&mut person);
    person.show();
    let mut entries = list_home(0);
    entries[0].size = Size::Exact(900 * GB);
    answer(&mut person, &effects, Size::Exact(1_200 * GB), entries);
    assert!(person.press_now(KeyCode::Char(' ')).is_empty());
    assert!(person.read_notice().contains("changed just before"));
    let mark = read_question(&person.type_key(' '));
    assert_eq!(mark.size, Size::Exact(900 * GB));
}

#[test]
fn enter_alone_never_confirms() {
    let mut person = see_home();
    select(&mut person);
    person.type_key('d');
    for _ in 0..4 {
        assert!(person.press(KeyCode::Enter).is_empty());
    }
    assert_eq!(person.app.stage, Stage::Confirm);
    assert!(person.read_notice().contains("Enter does not count"));
    let effects = person.type_key('y');
    let approved = read_approved(&effects);
    assert_eq!(approved.tool, Tool::Analyze);
    let item = &approved.findings.plan.items[0];
    assert_eq!(item.risk, Risk::Data);
}

#[test]
fn what_was_approved_stays_as_the_review_showed_it() {
    let mut person = see_home();
    select(&mut person);
    go_to(&mut person, "Music");
    select(&mut person);
    person.type_key('d');
    let before = person.look();
    assert!(before.contains("2 items selected, 230 GB"), "{before}");
    let root = Path::new(ROOT);
    let mut entries = list_home(0);
    entries.remove(0);
    let listing = build_listing(root, Size::Exact(GB), entries);
    let request = person.app.explorer.find_request();
    tell(&mut person, ExplorerNews::Opened { request, listing });
    assert_eq!(person.app.explorer.marks.count(), 1);
    assert_eq!(person.look(), before);
    person.press(KeyCode::Enter);
    let effects = person.type_key('y');
    let approved = read_approved(&effects);
    let paths: Vec<&Path> = approved
        .findings
        .iterate_ticked()
        .filter_map(|item| item.find_path())
        .collect();
    assert_eq!(paths, [root.join("Videos"), root.join("Music")]);
    for item in &approved.findings.plan.items {
        let mut marked = approved.marked.iter();
        let mark = marked.find(|mark| Some(&*mark.path) == item.find_path());
        let mark = mark.unwrap();
        assert_eq!((item.size, item.last_used), (mark.size, mark.newest));
        assert!(matches!(
            item.target,
            Target::Path { identity, method: Method::Trash, .. } if identity == mark.shown.identity
        ));
    }
}
