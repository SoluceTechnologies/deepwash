use std::path::{Path, PathBuf};

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, Size, Target, Tool};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{MB, ROOT, see_home, see_home_as, select, start_exploring_as};
use super::explorer_after_the_trash::{confirm, finish};
use super::overviewing::tell_last_time;
use super::person::Person;
use super::plans::{build_folder, list_folders};
use super::removing;
use crate::tui::explorer::ExplorerTask;
use crate::tui::message::{Effect, Message, Screen};

fn place(names: &[&str]) -> PathBuf {
    let start = PathBuf::from(ROOT);
    names.iter().fold(start, |place, name| place.join(name))
}

fn build(names: &[&str]) -> Item {
    let mut item = build_folder("app", "target", "build", Size::Exact(700 * MB), 30);
    let wanted = place(names);
    item.id = wanted.to_str().unwrap().into();
    if let Target::Path { path, .. } = &mut item.target {
        *path = wanted;
    }
    item
}

fn list_scans(effects: &[Effect]) -> Vec<Tool> {
    let scans = effects.iter().filter_map(|effect| match effect {
        Effect::StartScan(tool) => Some(*tool),
        _ => None,
    });
    scans.collect()
}

fn walks(effects: &[Effect]) -> bool {
    let is_walk = |effect: &Effect| matches!(effect, Effect::Explore(ExplorerTask::Walk { .. }));
    effects.iter().any(is_walk)
}

fn trash_videos(person: &mut Person, outcome: Outcome) -> Vec<Effect> {
    person.open_page(Screen::Analyze);
    person.press(KeyCode::Home);
    select(person);
    confirm(person);
    finish(person, &[("Videos", outcome)]);
    person.press(KeyCode::Enter)
}

fn see_everything(folder: &[&str]) -> Person {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    person.type_key('4');
    person.type_key('r');
    person.finish_scan(Tool::Purge, vec![build(folder)]);
    person.open_page(Screen::Analyze);
    let mut person = see_home_as(start_exploring_as(person));
    tell_last_time(&mut person);
    person
}

#[test]
fn a_list_that_holds_what_went_to_the_trash_is_scanned_again() {
    for folder in [
        &["Videos"][..],
        &["Videos", "app", "target"],
        &["Videos", "app"],
    ] {
        let mut person = see_everything(folder);
        let effects = trash_videos(&mut person, Outcome::Trashed);
        assert_eq!(list_scans(&effects), [Tool::Clean, Tool::Purge]);
        person.finish_scan(Tool::Purge, Vec::new());
        person.type_key('4');
        assert_eq!(person.read_notice(), "");
        assert!(person.list().findings.warnings.is_empty());
    }
}

#[test]
fn a_list_that_holds_a_folder_around_what_went_is_scanned_again() {
    let mut person = see_everything(&[]);
    let effects = trash_videos(&mut person, Outcome::Trashed);
    assert_eq!(list_scans(&effects), [Tool::Clean, Tool::Purge]);
}

#[test]
fn a_list_without_what_went_stays_as_it_is() {
    let mut person = see_everything(&["Videos-of-others", "target"]);
    let effects = trash_videos(&mut person, Outcome::Trashed);
    assert_eq!(list_scans(&effects), [Tool::Clean]);
    let mut person = see_everything(&["Videos"]);
    let effects = trash_videos(&mut person, Outcome::Skipped("vlc runs in it".into()));
    assert_eq!(list_scans(&effects), [Tool::Clean]);
}

#[test]
fn what_went_to_the_trash_leaves_no_last_total() {
    let mut person = see_everything(&["Videos"]);
    trash_videos(&mut person, Outcome::Trashed);
    for tool in Tool::IN_THE_OVERVIEW {
        assert_eq!(person.app.overview.find_last_total(*tool), None);
    }
}

#[test]
fn a_scan_that_was_at_work_during_the_removal_starts_again_when_it_ends() {
    let mut person = see_everything(&["Videos"]);
    person.type_key('4');
    person.type_key('r');
    let effects = trash_videos(&mut person, Outcome::Trashed);
    assert_eq!(list_scans(&effects), [Tool::Clean]);
    let scanned = super::plans::finish(vec![build(&["Videos"])], Vec::new());
    let end = Message::ScanDone(Tool::Purge, Ok(scanned));
    assert_eq!(list_scans(&person.app.update(end)), [Tool::Purge]);
    let scanned = super::plans::finish(Vec::new(), Vec::new());
    let end = Message::ScanDone(Tool::Purge, Ok(scanned));
    assert!(person.app.update(end).is_empty());
}

#[test]
fn the_explorer_reads_its_folders_again_after_a_removal_by_another_tool() {
    for (outcome, is_read_again) in [
        (Outcome::Removed, true),
        (Outcome::Failed("busy".into()), true),
        (Outcome::Skipped("kept".into()), false),
    ] {
        let mut person = see_home();
        person.type_key('4');
        person.finish_scan(Tool::Purge, list_folders());
        let id = person.list_ticked()[0].to_string();
        removing::confirm(&mut person);
        person.app.update(Message::Apply(ApplyEvent::Finished {
            id,
            outcome,
            freed: Size::Exact(0),
        }));
        person.app.update(Message::Applied(Ok(Report::default())));
        let effects = person.press(KeyCode::Enter);
        assert!(!walks(&effects), "{effects:?}");
        let effects = person.open_page(Screen::Analyze);
        assert_eq!(walks(&effects), is_read_again, "{effects:?}");
        person.type_key('4');
        assert!(!walks(&person.open_page(Screen::Analyze)));
        assert_eq!(person.app.explorer.root, Path::new(ROOT));
    }
}
