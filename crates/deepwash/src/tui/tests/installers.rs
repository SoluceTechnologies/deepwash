use std::path::PathBuf;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, Method, Risk, Size, Target, Tool};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{build_folder, leave_unticked, protect};
use super::recorded::compare;
use crate::tui::message::{Message, Stage};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];
const AGAIN: &str = "you have to find it again when you need it: this version may no longer be offered, and one that you made yourself does not come back";

fn build_installer(folder: &str, name: &str, kind: &str, size: Size, days: u32) -> Item {
    let mut item = build_folder("", "", kind, size, days);
    let folder = PathBuf::from(format!("/home/zoe/{folder}"));
    let place = PathBuf::from(format!("{}/{name}", folder.display()));
    if let Target::Path {
        path, root, method, ..
    } = &mut item.target
    {
        path.clone_from(&place);
        root.clone_from(&folder);
        *method = Method::Trash;
    }
    Item {
        id: place.to_str().unwrap().into(),
        tool: Tool::Installer,
        group: folder.to_str().unwrap().into(),
        label: name.into(),
        ..item
    }
}

pub fn list_installers() -> Vec<Item> {
    let image = "Windows Installer package";
    let editor = build_installer(
        "Downloads",
        "Editor-4.2.msi",
        image,
        Size::Exact(412_000_000),
        48,
    );
    let setup = build_installer(
        "Downloads",
        "printer_2.1_amd64.deb",
        "Debian package",
        Size::Exact(38_000_000),
        210,
    );
    let painter = build_installer(
        "Downloads",
        "Painter.AppImage",
        "AppImage",
        Size::Exact(97_000_000),
        90,
    );
    let disc = build_installer(
        "Desktop",
        "rescue.iso",
        "ISO image",
        Size::Exact(2_900_000_000),
        400,
    );
    vec![
        leave_unticked(
            disc,
            Risk::Data,
            "a disk image may be one that you made yourself, or the only copy that you have",
        ),
        leave_unticked(editor, Risk::Costly, AGAIN),
        protect(
            painter,
            "a launcher of your desktop or a link to your programs starts this file, so it is a program that you use",
            "in use",
        ),
        leave_unticked(setup, Risk::Costly, AGAIN),
    ]
}

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

#[test]
fn a_complete_list_of_installers() {
    let person = Person::see(Tool::Installer, list_installers());
    compare_every_size(person, "installers");
}

#[test]
fn a_review_of_installers() {
    let mut person = Person::see(Tool::Installer, list_installers());
    for name in ["Editor", "rescue"] {
        person.go_to(name);
        person.type_key(' ');
    }
    person.press(KeyCode::Enter);
    compare_every_size(person, "installer_review");
}

#[test]
fn a_result_with_installers_that_wait_in_the_trash() {
    let mut person = Person::see(Tool::Installer, list_installers());
    person.go_to("Editor");
    person.type_key(' ');
    for _ in 0..3 {
        person.press(KeyCode::Enter);
    }
    let id = "/home/zoe/Downloads/Editor-4.2.msi".to_string();
    let started = ApplyEvent::Started(id.clone());
    person.app.update(Message::Apply(started));
    person.app.update(Message::Apply(ApplyEvent::Finished {
        id,
        outcome: Outcome::Trashed,
        freed: Size::Exact(0),
    }));
    let report = Report {
        trashed: 1,
        in_trash: Size::Exact(412_000_000),
        in_trash_at: Some("/home/zoe/.local/share/Trash".into()),
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    compare_every_size(person, "installer_result");
}

#[test]
fn an_installer_is_never_called_slow_to_rebuild() {
    let mut person = Person::see(Tool::Installer, list_installers());
    person.resize(140, 40);
    let screen = person.look();
    assert!(screen.contains("to download again"), "{screen}");
    assert!(!screen.contains("rebuild"), "{screen}");
    person.type_key('g');
    let notice = person.read_notice();
    assert!(notice.contains("grouped by folder already"), "{notice}");
}

#[test]
fn nothing_goes_before_a_person_chose_it() {
    let mut person = Person::see(Tool::Installer, list_installers());
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::List);
    person.type_key('a');
    assert_eq!(person.list().ticks.count(), 2);
}

#[test]
fn the_menu_of_a_narrow_terminal_names_every_page() {
    let mut person = Person::see(Tool::Installer, list_installers());
    person.resize(80, 24);
    let screen = person.look();
    let menu: Vec<&str> = screen.lines().take(2).collect();
    let menu = menu.join(" ");
    for name in [
        "1 Overview",
        "[5 Installer]",
        "6 Uninstall",
        "7 Analyze",
        "9 Optimize",
    ] {
        assert!(menu.contains(name), "{menu}");
    }
    assert!(menu.ends_with("0 History"), "{menu}");
    person.resize(80, 19);
    let screen = person.look();
    let menu = screen.lines().next().unwrap();
    assert!(menu.contains(" 4 [5 Installer] 6  7  8  9  0"), "{menu}");
}
