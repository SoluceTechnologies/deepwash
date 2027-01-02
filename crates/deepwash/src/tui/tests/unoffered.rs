use deepwash_core::model::{Item, ScanEvent, Size, Tool};
use deepwash_core::scan::LastTotals;
use ratatui::crossterm::event::KeyCode;

use super::caches::list_caches;
use super::objects::list_objects;
use super::person::Person;
use super::plans::{finish, list_folders, tell_opening};
use crate::out::words::{describe_tool, name_tool};
use crate::tui::message::{Effect, Message, Screen, Stage};
use crate::tui::overview::DiskNews;

const NOT_OFFERED: [Tool; 2] = [Tool::Installer, Tool::Analyze];

fn list_items_of(tool: Tool) -> Vec<Item> {
    let mut items = list_folders();
    for item in &mut items {
        item.tool = tool;
        item.size = Size::Exact(777_000_000_000);
    }
    items
}

#[test]
fn the_overview_scans_only_what_is_offered() {
    let mut person = Person::open(Screen::Purge);
    person.finish_scan(Tool::Purge, list_folders());
    person.type_key('1');
    person.finish_scan(Tool::Clean, list_caches());
    person.finish_scan(Tool::Docker, list_objects());
    let effects = person.type_key('r');
    assert!(matches!(
        effects[..],
        [
            Effect::StartScan(Tool::Clean),
            Effect::StartScan(Tool::Docker),
            Effect::StartScan(Tool::Purge),
            Effect::ReadDisk
        ]
    ));
}

#[test]
fn news_of_a_tool_that_is_not_offered_change_no_page_and_no_other_list() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    let pages = |person: &mut Person| {
        ['1', '2', '3', '4', '1'].map(|key| {
            person.type_key(key);
            person.look()
        })
    };
    let before = pages(&mut person);
    for tool in NOT_OFFERED {
        let item = list_items_of(tool).remove(0);
        person
            .app
            .update(Message::Scan(tool, ScanEvent::Item(item)));
        let scanned = finish(list_items_of(tool), Vec::new());
        person.app.update(Message::ScanDone(tool, Ok(scanned)));
        person.app.update(Message::DiskRead(DiskNews {
            free_space: None,
            last_totals: vec![LastTotals {
                tool,
                size: Size::Exact(777_000_000_000),
                at: tell_opening(),
            }],
        }));
    }
    let after = pages(&mut person);
    for (before, after) in before.iter().zip(&after).skip(1).take(3) {
        assert_eq!(before, after);
    }
    for page in after {
        assert!(!page.contains("777"), "{page}");
        for tool in NOT_OFFERED {
            assert!(!page.contains(describe_tool(tool)), "{page}");
            let pages = Screen::ALL.into_iter().map(Screen::name);
            let own_pages = pages.filter(|name| *name == name_tool(tool)).count();
            let named = page.matches(name_tool(tool)).count();
            assert_eq!(named, own_pages, "{page}");
        }
    }
}

#[test]
fn a_tool_without_a_page_opens_none() {
    let with_a_page = Screen::ALL.into_iter().filter_map(Screen::find_tool);
    let expected = [Tool::Clean, Tool::Docker, Tool::Purge, Tool::Optimize];
    assert_eq!(with_a_page.collect::<Vec<_>>(), expected);
    let without_a_tool = Screen::ALL.into_iter();
    let without_a_tool = without_a_tool.filter(|screen| screen.find_tool().is_none());
    let expected = [
        Screen::Overview,
        Screen::Analyze,
        Screen::Status,
        Screen::History,
    ];
    assert_eq!(without_a_tool.collect::<Vec<_>>(), expected);
    for tool in Tool::ALL {
        assert_eq!(Screen::of(tool).is_some(), !NOT_OFFERED.contains(&tool));
        assert!(Screen::of(tool).is_none_or(|screen| screen.find_tool() == Some(tool)));
    }
    for tool in NOT_OFFERED {
        let mut person = Person::open(Screen::Overview);
        person.finish_every_scan();
        person.app.overview.pointed = tool;
        assert!(person.press(KeyCode::Enter).is_empty());
        assert_eq!(person.app.screen, Screen::Overview);
        assert_eq!(person.app.stage, Stage::List);
    }
}
