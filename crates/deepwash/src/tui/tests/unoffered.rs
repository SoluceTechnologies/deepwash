use deepwash_core::model::{Item, ScanEvent, Size, Tool};
use deepwash_core::scan::LastTotals;

use super::caches::list_caches;
use super::installers::list_installers;
use super::objects::list_objects;
use super::person::Person;
use super::plans::{finish, list_folders, tell_opening};
use crate::out::words::{describe_tool, name_tool};
use crate::tui::message::{Effect, Message, Screen};
use crate::tui::overview::DiskNews;

const NOT_OFFERED: Tool = Tool::Analyze;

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
    person.finish_scan(Tool::Installer, list_installers());
    let effects = person.type_key('r');
    assert!(matches!(
        effects[..],
        [
            Effect::StartScan(Tool::Clean),
            Effect::StartScan(Tool::Docker),
            Effect::StartScan(Tool::Purge),
            Effect::StartScan(Tool::Installer),
            Effect::ReadDisk
        ]
    ));
}

#[test]
fn news_of_a_tool_that_is_not_offered_change_no_page_and_no_other_list() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    let pages = |person: &mut Person| {
        ['1', '2', '3', '4', '5', '1'].map(|key| {
            person.type_key(key);
            person.look()
        })
    };
    let before = pages(&mut person);
    let tool = NOT_OFFERED;
    let item = list_items_of(tool).remove(0);
    person
        .app
        .update(Message::Scan(tool, ScanEvent::Item(item)));
    let scanned = finish(list_items_of(tool), Vec::new());
    person.app.update(Message::ScanDone(tool, Ok(scanned)));
    person.app.update(Message::DiskRead(DiskNews {
        free_space: None,
        total_space: None,
        last_totals: vec![LastTotals {
            tool,
            size: Size::Exact(777_000_000_000),
            at: tell_opening(),
        }],
    }));
    let after = pages(&mut person);
    for (before, after) in before.iter().zip(&after).skip(1).take(4) {
        assert_eq!(before, after);
    }
    for page in after {
        assert!(!page.contains("777"), "{page}");
        assert!(!page.contains(describe_tool(NOT_OFFERED)), "{page}");
        let named = page.matches(name_tool(NOT_OFFERED)).count();
        assert_eq!(named, 1, "{page}");
    }
}

#[test]
fn every_offered_tool_has_one_page_and_every_page_its_tool() {
    let with_a_page = Screen::ALL.into_iter().filter_map(Screen::find_tool);
    let in_the_menu_only = [Tool::Uninstall, Tool::Optimize];
    let expected_tools = [Tool::IN_THE_OVERVIEW, &in_the_menu_only].concat();
    assert_eq!(with_a_page.collect::<Vec<_>>(), expected_tools);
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
        let is_offered = expected_tools.contains(&tool);
        assert_eq!(Screen::of(tool).is_some(), is_offered);
        assert!(Screen::of(tool).is_none_or(|screen| screen.find_tool() == Some(tool)));
    }
}
