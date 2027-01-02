use std::sync::{Arc, Mutex};

use deepwash_core::config::Config;
use deepwash_core::exec::OwnerTools;
use deepwash_core::model::{CancelToken, Tool};
use deepwash_core::safety::Guard;

use super::fixtures::{create_cache, create_project, find_made_up_home};
use super::incomplete_engines::Deaf;
use super::late_settings::write_settings;
use crate::cli::{ItemChoice, PurgeArgs};
use crate::commands::SearchArguments;
use crate::commands::purge::open_project_search;
use crate::run::{Findings, MakeGuard, Removal, Work, open_journal, remove, take_lock};

struct NotesSettings<'a> {
    guards: &'a dyn MakeGuard,
    noted_days: Mutex<Vec<u32>>,
}

impl MakeGuard for NotesSettings<'_> {
    fn make_guard(&self, config: &Config) -> Arc<dyn Guard> {
        self.noted_days.lock().unwrap().push(config.recent_days);
        self.guards.make_guard(config)
    }
}

#[test]
fn settings_changed_before_the_removal_reach_the_guard() {
    let name = "commands::tests::tools::settings_changed_before_the_removal_reach_the_guard";
    if find_made_up_home(name).is_none() {
        return;
    }
    write_settings("recent_days = 3");
    let cancel = CancelToken::new();
    let (session, search) = open_project_search(&PurgeArgs::default(), &cancel).unwrap();
    let guards = NotesSettings {
        guards: &search.guard,
        noted_days: Mutex::default(),
    };
    let work = Work::Folders {
        provider: &search.provider,
        guards: &guards,
    };
    write_settings("recent_days = 60");
    let taken = take_lock(&session.dirs, false).unwrap();
    let mut opened = open_journal(&session.dirs, &taken, false, false).unwrap();
    let removal = Removal {
        session: &session,
        cancel: &cancel,
        journal: &mut opened.journal,
        goes_on_without_journal: false,
        observer: &mut Deaf,
        owner_tools: &OwnerTools::of_this_computer(),
    };
    remove(&work, &Findings::default(), &[], removal).unwrap();
    assert_eq!(*guards.noted_days.lock().unwrap(), [60]);
}

#[test]
fn a_tool_without_a_search_is_never_answered_by_another_one() {
    let name = "commands::tests::tools::a_tool_without_a_search_is_never_answered_by_another_one";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    create_project(&home);
    let arguments = SearchArguments::default();
    for tool in [Tool::Installer, Tool::Analyze] {
        assert!(!Tool::IN_THE_OVERVIEW.contains(&tool));
        assert!(arguments.find_choice(tool).is_none());
        let choice = ItemChoice::default();
        let found = arguments.search(tool, &choice, &mut Deaf, &CancelToken::new());
        let failure = found.map(|_| ()).unwrap_err();
        assert!(failure.message.contains(tool.name()), "{}", failure.message);
    }
}

#[test]
fn each_offered_folder_tool_finds_its_own_items_only() {
    let name = "commands::tests::tools::each_offered_folder_tool_finds_its_own_items_only";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    create_project(&home);
    create_cache(&home);
    let arguments = SearchArguments::default();
    for tool in [Tool::Clean, Tool::Purge] {
        let choice = ItemChoice::default();
        let found = arguments.search(tool, &choice, &mut Deaf, &CancelToken::new());
        let (_, findings) = found.unwrap();
        let tools: Vec<Tool> = findings.plan.items.iter().map(|item| item.tool).collect();
        assert_eq!(tools, [tool]);
    }
}
