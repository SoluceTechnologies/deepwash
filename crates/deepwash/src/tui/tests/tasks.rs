use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Risk, Size, Tool, Weight, WhyNotTicked};
use deepwash_core::providers::DELETES;
use ratatui::crossterm::event::KeyCode;

use super::caches::list_caches;
use super::person::Person;
use super::task_items::{list_everything, review_both_tasks, see_the_tasks};
use super::task_screens::compare_every_size;
use crate::tui::message::{Effect, Message, Screen, Stage};

#[test]
fn the_review_says_what_changes_and_shows_the_command() {
    let mut person = review_both_tasks();
    person.resize(70, 24);
    let words: Vec<String> = person.look().split_whitespace().map(Into::into).collect();
    let page = words.join(" ");
    for text in [
        "Will be done",
        "Writes the files of ~/.local/share/mime again",
        "Runs: /usr/bin/update-mime-database",
        "Runs: sudo /usr/bin/killall -HUP mDNSResponder",
        "although only useful when a site does not open",
    ] {
        assert!(page.contains(text), "{text}\n{}", person.look());
    }
    assert!(!page.contains("emove"), "{}", person.look());
    compare_every_size(person, "task_review");
}

#[test]
fn a_question_about_tasks() {
    let mut person = review_both_tasks();
    person.press(KeyCode::Enter);
    let page = person.look();
    assert!(
        page.contains("Do 2 tasks now?") && !page.contains("emove"),
        "{page}"
    );
    compare_every_size(person, "task_question");
}

#[test]
fn the_result_of_tasks() {
    let mut person = review_both_tasks();
    person.press(KeyCode::Enter);
    let effects = person.press(KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::Apply(approved)] if approved.tool == Tool::Optimize));
    for (id, outcome) in [
        ("file-types", Outcome::Removed),
        ("dns-cache", Outcome::Skipped("sudo refused".into())),
    ] {
        person
            .app
            .update(Message::Apply(ApplyEvent::Started(id.into())));
        let freed = Size::Exact(0);
        let ended = ApplyEvent::Finished {
            id: id.into(),
            outcome,
            freed,
        };
        person.app.update(Message::Apply(ended));
    }
    let report = Report {
        removed: 1,
        skipped: 1,
        free_space_gain: Some(4_096),
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    let page = person.look();
    assert!(page.contains("Done: 1 task. Skipped: 1."), "{page}");
    assert!(!page.contains("emove") && !page.contains("space"), "{page}");
    compare_every_size(person, "task_result");
}

#[test]
fn reports_stand_last_without_a_box() {
    let mut person = see_the_tasks();
    let page = person.look();
    let find = |text: &str| page.find(text).unwrap_or_else(|| panic!("{text}\n{page}"));
    assert!(find("Forget stored") < find("Background services that failed"));
    let rows = page
        .lines()
        .filter(|line| line.contains("Background services"));
    assert!(
        rows.clone().count() > 0 && rows.clone().all(|row| !row.contains('[')),
        "{page}"
    );
    person.go_to("failed-services");
    person.type_key(' ');
    assert!(person.read_notice().contains("only you can decide"));
    assert_eq!(person.list_ticked(), ["file-types"]);
}

#[test]
fn everything_can_be_selected_but_reports_and_what_is_fine() {
    let mut person = see_the_tasks();
    person.type_key('a');
    assert_eq!(person.list_ticked(), ["file-types", "dns-cache"]);
    assert!(person.read_notice().contains("Selected 1 more task."));
    person.type_key('n');
    assert!(person.read_notice().contains("Unselected 2 tasks."));
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::List);
    assert!(person.read_notice().contains("Space selects the task"));
}

#[test]
fn the_overview_total_does_not_change() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    let before = person.look();
    person.open_page(Screen::Optimize);
    person.finish_scan(Tool::Optimize, list_everything());
    person.open_page(Screen::Overview);
    let after = person.look();
    let leave_out_the_menu = |page: &str| {
        let panels = page
            .lines()
            .map(|line| line.split_once('│').map_or(line, |(_, it)| it));
        panels.collect::<Vec<_>>().join("\n")
    };
    assert_eq!(leave_out_the_menu(&before), leave_out_the_menu(&after));
    assert!(
        person
            .app
            .overview
            .find_last_total(Tool::Optimize)
            .is_none()
    );
}

#[test]
fn the_checks_start_when_the_page_opens_and_not_before() {
    let mut person = Person::open(Screen::Clean);
    person.finish_scan(Tool::Clean, list_caches());
    let effects = person.open_page(Screen::Optimize);
    assert!(matches!(effects[..], [Effect::StartScan(Tool::Optimize)]));
    person.wait(Duration::from_secs(1));
    assert!(person.type_key('r').is_empty());
    person.finish_scan(Tool::Optimize, list_everything());
    let effects = person.type_key('r');
    assert!(matches!(effects[..], [Effect::StartScan(Tool::Optimize)]));
}

#[test]
fn the_page_moves_while_only_its_own_checks_are_at_work() {
    let mut person = Person::open(Screen::Optimize);
    person.wait(Duration::from_secs(1));
    person.app.update(Message::Drawn(person.now));
    person.app.take_need_for_drawing();
    let drawn = (1..20).filter(|step| {
        let now = person.now + Duration::from_millis(60 * step);
        person.app.update(Message::Tick(now));
        person.app.take_need_for_drawing()
    });
    assert!(drawn.count() > 5);
}

#[test]
fn a_row_says_when_its_task_needs_the_administrator() {
    let mut person = see_the_tasks();
    for (width, expected) in [
        (140, "if you need it, administrator"),
        (60, "administrator"),
    ] {
        person.resize(width, 30);
        let page = person.look();
        let mut rows = page.lines().filter(|line| line.contains("Forget stored"));
        assert!(
            rows.next().unwrap().trim_end().ends_with(expected),
            "{page}"
        );
        assert!(
            page.contains("Forget stored addresses of web sites"),
            "{page}"
        );
    }
}

#[test]
fn a_task_that_would_delete_a_file_says_so_and_is_left_out_of_everything() {
    let mut items = list_everything();
    items[0].risk = Risk::Data;
    items[0].preselected = false;
    let reason = "its command would delete image/x-mine.xml";
    items[0].reasons_not_ticked = vec![WhyNotTicked::new(reason, Weight::OnlyCopy)];
    items[0]
        .details
        .push((DELETES.into(), "image/x-mine.xml".into()));
    let mut person = Person::see(Tool::Optimize, items);
    let page = person.look();
    let mut rows = page
        .lines()
        .filter(|line| line.contains("Renew the list of file"));
    assert!(
        rows.next().unwrap().trim_end().ends_with("deletes files"),
        "{page}"
    );
    person.type_key('a');
    assert_eq!(person.list_ticked(), ["dns-cache"]);
    person.go_to("file-types");
    person.type_key(' ');
    person.press(KeyCode::Enter);
    let page = person.look();
    assert!(page.contains("It would delete: image/x-mine.xml"), "{page}");
}
