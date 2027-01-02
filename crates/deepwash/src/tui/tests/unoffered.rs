use deepwash_core::model::Tool;

use super::caches::list_caches;
use super::installers::list_installers;
use super::objects::list_objects;
use super::person::Person;
use super::plans::list_folders;
use crate::tui::message::{Effect, Screen};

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
fn every_offered_tool_has_one_page_and_every_page_its_tool() {
    let with_a_page = Screen::ALL.into_iter().filter_map(Screen::find_tool);
    assert_eq!(with_a_page.collect::<Vec<_>>(), Tool::OFFERED);
    for tool in Tool::ALL {
        let is_offered = Tool::OFFERED.contains(&tool);
        assert_eq!(Screen::of(tool).is_some(), is_offered);
        assert!(Screen::of(tool).is_none_or(|screen| screen.find_tool() == Some(tool)));
    }
}
