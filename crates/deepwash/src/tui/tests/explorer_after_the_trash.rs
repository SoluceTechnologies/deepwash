use std::path::Path;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::Size;
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, ROOT, answer, finish_walk, go_to, list_home, open_videos, read_request, see_home, select,
};
use super::person::Person;
use crate::exit::Exit;
use crate::tui::explorer::ExplorerTask;
use crate::tui::message::{Effect, Message, Stage};

pub fn confirm(person: &mut Person) -> Vec<Effect> {
    assert!(person.type_key('d').is_empty());
    assert_eq!(person.app.stage, Stage::Review);
    assert!(person.press(KeyCode::Enter).is_empty());
    assert_eq!(person.app.stage, Stage::Confirm);
    person.type_key('y')
}

pub fn finish(person: &mut Person, outcomes: &[(&str, Outcome)]) {
    for (name, outcome) in outcomes {
        let id = Path::new(ROOT).join(name).to_str().unwrap().to_string();
        person
            .app
            .update(Message::Apply(ApplyEvent::Started(id.clone())));
        person.app.update(Message::Apply(ApplyEvent::Finished {
            id,
            outcome: outcome.clone(),
            freed: Size::Exact(0),
        }));
    }
    let count = |wanted: fn(&Outcome) -> bool| {
        let found = outcomes.iter().filter(|(_, outcome)| wanted(outcome));
        u32::try_from(found.count()).unwrap()
    };
    let trashed = count(|outcome| *outcome == Outcome::Trashed);
    let report = Report {
        trashed,
        skipped: count(|outcome| matches!(outcome, Outcome::Skipped(_))),
        in_trash: Size::Exact(u64::from(trashed) * 212 * GB),
        in_trash_at: (trashed > 0).then(|| "/home/zoe/.local/share/Trash".into()),
        free_space_gain: (trashed > 0).then_some(-4_096),
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    assert_eq!(person.app.stage, Stage::Result);
}

#[test]
fn the_folders_are_read_again_after_the_removal_and_only_what_stayed_is_selected() {
    let mut person = see_home();
    open_videos(&mut person);
    select(&mut person);
    let effects = person.press(KeyCode::Esc);
    answer(&mut person, &effects, Size::Exact(382 * GB), list_home(0));
    for name in ["Videos", "Music"] {
        go_to(&mut person, name);
        select(&mut person);
    }
    confirm(&mut person);
    let stayed = Outcome::Skipped("vlc runs in it".into());
    finish(
        &mut person,
        &[("Videos", Outcome::Trashed), ("Music", stayed)],
    );
    let effects = person.press(KeyCode::Enter);
    let [Effect::Explore(ExplorerTask::Walk { marked, .. })] = &effects[..] else {
        panic!("{effects:?}");
    };
    let marked: Vec<&Path> = marked.iter().map(|mark| &*mark.path).collect();
    assert_eq!(marked, [Path::new(ROOT).join("Music")]);
    assert_eq!(person.app.stage, Stage::List);
    assert!(person.app.explorer.is_walking());
    let effects = finish_walk(&mut person);
    assert_eq!(read_request(&effects).1, Path::new(ROOT));
    let mut entries = list_home(0);
    entries.remove(0);
    answer(&mut person, &effects, Size::Exact(170 * GB), entries);
    assert_eq!(person.read_notice(), "");
    assert!(person.look().contains("1 item selected, 18 GB"));
    assert_eq!(person.app.conclude(), Exit::Success);
}

#[test]
fn nothing_in_analyze_offers_a_permanent_removal() {
    let mut person = see_home();
    select(&mut person);
    let mut pages = vec![person.look()];
    person.type_key('d');
    pages.push(person.look());
    person.press(KeyCode::Enter);
    pages.push(person.look());
    person.type_key('y');
    pages.push(person.look());
    person.type_key('q');
    pages.push(person.look());
    finish(&mut person, &[("Videos", Outcome::Trashed)]);
    pages.push(person.look());
    for page in pages {
        for wrong in ["permanent", "freed", "emove", "for good"] {
            assert!(!page.contains(wrong), "{wrong}: {page}");
        }
    }
    let farewell = &person.app.list_farewells()[0];
    assert!(farewell.contains("Moved to the Trash"), "{farewell}");
    assert!(
        farewell.contains("free when the Trash is emptied"),
        "{farewell}"
    );
    assert!(!farewell.contains("emoved 0"), "{farewell}");
}
