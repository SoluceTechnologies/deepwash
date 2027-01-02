use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report, StillThere};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, ScanEvent, Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::application_samples::{
    OFFICE, VIDEO, VIDEO_DATA, choose_some, compare_every_size, list_applications, list_shown,
    refuse, see_applications,
};
use super::person::Person;
use super::recorded::compare;
use crate::tui::message::{Effect, Message, Screen};

#[test]
fn a_complete_list_of_applications() {
    compare_every_size(see_applications(), "applications");
}

#[test]
fn a_review_of_applications_says_everything_that_goes() {
    compare_every_size(choose_some(), "application_review");
    let mut person = choose_some();
    person.resize(60, 16);
    let mut pages = String::new();
    for _ in 0..60 {
        pages.push_str(&person.look());
        person.press(KeyCode::Down);
    }
    let words: Vec<&str> = pages.split_whitespace().collect();
    let shown = words.join(" ");
    for package in [
        "office-suite 7.2,",
        "office-draw 7.2,",
        "office-help-en",
        "office-writer 7.2",
    ] {
        assert!(shown.contains(package), "{package}");
    }
}

#[test]
fn the_last_question_counts_the_applications() {
    let mut person = choose_some();
    person.press(KeyCode::Enter);
    compare_every_size(person, "application_question");
}

#[test]
#[cfg_attr(
    windows,
    ignore = "its page holds the advice about the Trash, which is not given on Windows"
)]
fn a_result_names_what_stays_and_what_appeared() {
    let mut person = choose_some();
    person.press(KeyCode::Enter);
    let effects = person.type_key('y');
    assert!(matches!(effects[..], [Effect::Apply(_)]));
    let failure = "apt-get also removed what was not shown: office-fonts. To install it again, type 'sudo apt-get install office-fonts'";
    for (id, outcome) in [
        (VIDEO, Outcome::Removed),
        (OFFICE, Outcome::Failed(failure.into())),
        (VIDEO_DATA, Outcome::Trashed),
    ] {
        person
            .app
            .update(Message::Apply(ApplyEvent::Started(id.into())));
        person.app.update(Message::Apply(ApplyEvent::Finished {
            id: id.into(),
            freed: Size::Estimated(if outcome == Outcome::Removed {
                1_900_000_000
            } else {
                0
            }),
            outcome,
        }));
    }
    let report = Report {
        removed: 1,
        trashed: 1,
        failed: 1,
        freed: Size::Estimated(1_900_000_000),
        in_trash: Size::Exact(3_400_000_000),
        in_trash_at: Some("/home/zoe/.local/share/Trash".into()),
        still_there: vec![
            StillThere::NotSelected("/home/zoe/.config/made-up".into()),
            StillThere::Refused {
                path: "/home/zoe/.var/app/org.acme.Kept".into(),
                reason: "it is in the keep list".into(),
            },
            StillThere::NotShown("/home/zoe/.var/app/org.acme.New".into()),
        ],
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    compare_every_size(person, "application_result");
}

#[test]
fn applications_appear_while_their_package_manager_is_still_asked() {
    let mut person = Person::open(Screen::Uninstall);
    let [video, .., files, _] = &list_applications()[..] else {
        panic!();
    };
    let seen = |item: &Item| refuse(item.clone(), "Deepwash still looks at it", "not available");
    for item in [video, files] {
        let event = ScanEvent::Seen(seen(item));
        person.app.update(Message::Scan(Tool::Uninstall, event));
    }
    let awaited = "Waiting for Snap, Flatpak. The first list takes longer on a slow disk.";
    person
        .app
        .update(Message::ScanWaits(Tool::Uninstall, awaited.into()));
    person.wait(Duration::from_secs(1));
    person.type_key(' ');
    assert_eq!(person.list().ticks.count(), 0);
    for size in [(100, 30), (60, 16)] {
        compare(&mut person, "applications_arriving", size);
    }
    let event = ScanEvent::Item(video.clone());
    person.app.update(Message::Scan(Tool::Uninstall, event));
    assert_eq!(list_shown(&person), ["Video Studio", "Files"]);
}
