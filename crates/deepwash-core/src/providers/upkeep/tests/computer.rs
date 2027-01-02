use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;

use crate::exec::apply_fixtures::{Applied, Workshop};
use crate::exec::owner_fixtures::MadeUpSystem;
use crate::model::{CancelToken, Item, Plan, Provider, ScanEvent, Selection, Tool};
use crate::providers::{Upkeep, UpkeepGuard, rank_upkeep};

pub const ONE_FAILED: &str = "echo 'acme.service loaded failed failed Acme'";
pub const UPDATE: &str = "echo \"$1\" >> updated.log; echo 2.4 > \"$1/version\"";
pub const TYPES: &str = ".local/share/mime";

pub struct TestComputer {
    pub system: MadeUpSystem,
    pub workshop: Workshop,
}

impl TestComputer {
    pub fn new() -> Self {
        let mut workshop = Workshop::new();
        let root = workshop.home.outer_folder().join("system");
        let system = MadeUpSystem::at(&root, &workshop.home.dirs.home);
        for folder in ["run/systemd/system", "run/systemd/resolve"] {
            fs::create_dir_all(system.in_root(folder)).unwrap();
        }
        workshop.owner_tools = system.tools();
        let mut computer = Self { system, workshop };
        let guard = computer.make_guard();
        computer.workshop.guard_tool_with(Tool::Optimize, guard);
        computer
    }

    pub fn with_a_new_file_type() -> Self {
        let computer = Self::new();
        (computer.system).add_user_program("update-mime-database", UPDATE);
        let packages = computer.find_types().join("packages");
        fs::create_dir_all(&packages).unwrap();
        fs::write(packages.join("acme.xml"), "<mime-info/>").unwrap();
        computer
    }

    pub fn find_types(&self) -> PathBuf {
        self.workshop.home.path(TYPES)
    }

    pub fn scan(&mut self) -> &Plan {
        let events = self.list_events().into_iter();
        let items = events.filter_map(|event| match event {
            ScanEvent::Item(item) => Some(item),
            _ => None,
        });
        self.workshop.plan.items = items.collect();
        self.workshop.plan.items.sort_by_key(rank_upkeep);
        &self.workshop.plan
    }

    pub fn list_events(&self) -> Vec<ScanEvent> {
        let upkeep = Upkeep {
            dirs: self.workshop.home.dirs.clone(),
            tools: self.system.tools(),
        };
        let (sender, events) = mpsc::channel();
        upkeep.scan(&CancelToken::new(), &sender).unwrap();
        drop(sender);
        events.into_iter().collect()
    }

    pub fn make_guard(&self) -> UpkeepGuard {
        UpkeepGuard {
            dirs: self.workshop.home.dirs.clone(),
            tools: self.system.tools(),
            cancel: CancelToken::new(),
        }
    }

    pub fn apply(&self, ids: &[&str]) -> Applied {
        let plan = &self.workshop.plan;
        let mut selection = Selection::preselected(plan);
        let ids: Vec<String> = ids.iter().map(|id| (*id).to_string()).collect();
        let refused = selection.tick_what_may_go(plan, &ids);
        assert!(refused.is_empty(), "{refused:?}");
        self.workshop.apply_selection(&selection, None, |_| {})
    }

    pub fn find(&self, id: &str) -> &Item {
        let items = &self.workshop.plan.items;
        let item = items.iter().find(|item| item.id == id);
        item.unwrap_or_else(|| panic!("no {id} in {items:#?}"))
    }
}
