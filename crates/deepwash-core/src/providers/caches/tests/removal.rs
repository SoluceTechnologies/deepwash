use std::ffi::OsString;

use super::fixtures::Workshop;
use super::made_up_disk::MadeUpDisk;
use crate::exec::OwnerTools;
use crate::exec::apply_fixtures::{self, Applied};
use crate::model::{Item, Plan, Selection, Tool};
use crate::platform::RunningPrograms;
use crate::providers::CacheGuard;
use crate::providers::caches::surroundings::Surroundings;
use crate::rules::RuleBook;
use crate::safety::{Guard, System};

struct GuardInAMadeUpHome {
    guard: CacheGuard,
    system: System,
    variables: Vec<(&'static str, OsString)>,
    owner_tools: OwnerTools,
    after_its_answer: Option<Change>,
}

impl GuardInAMadeUpHome {
    fn with_surroundings<T>(&self, act: impl FnOnce(&Surroundings) -> T) -> T {
        let find_variable = |wanted: &str| {
            let mut variables = self.variables.iter();
            let found = variables.find(|(name, _)| *name == wanted);
            found.map(|(_, value)| value.clone())
        };
        act(&Surroundings {
            system: self.system,
            variables: &find_variable,
            disk: &MadeUpDisk::default(),
            mounts: self.guard.walker.mounts(),
            read_programs: &|| Some(RunningPrograms::make_up(&[], &[])),
            owner_tools: self.owner_tools.clone(),
            smallest_unknown_folder: u64::MAX,
        })
    }
}

impl Guard for GuardInAMadeUpHome {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        let answer = self.with_surroundings(|surroundings| self.guard.check(item, surroundings));
        if let Some(change) = &self.after_its_answer {
            change();
        }
        answer.map_err(|objection| objection.to_string())
    }

    fn list_beginnings_of_only_copies(&self, item: &Item) -> Vec<String> {
        self.with_surroundings(|surroundings| self.guard.list_beginnings(item, surroundings))
    }
}

type Change = Box<dyn Fn() + Send + Sync>;

pub struct Removal {
    pub workshop: Workshop,
    pub cleaner: apply_fixtures::Workshop,
    pub after_the_guard: Option<Change>,
}

impl Removal {
    pub fn prepare(rules: &'static RuleBook, system: System) -> Self {
        let cleaner = apply_fixtures::Workshop::new();
        let mut workshop = Workshop::with_book(rules, system);
        workshop.owner_tools = cleaner.owner_tools.clone();
        workshop.home.clone_from(&cleaner.home.dirs.home);
        workshop.shown_home.clone_from(&cleaner.home.dirs.home);
        Self {
            workshop,
            cleaner,
            after_the_guard: None,
        }
    }

    pub fn remove(&mut self, choose: impl FnOnce(&Plan) -> Selection) -> Applied {
        self.cleaner.plan = self.workshop.scan();
        let guard = GuardInAMadeUpHome {
            guard: self.workshop.guard(),
            system: self.workshop.system,
            variables: self.workshop.variables.clone(),
            owner_tools: self.workshop.owner_tools.clone(),
            after_its_answer: self.after_the_guard.take(),
        };
        self.cleaner.guard_tool_with(Tool::Clean, guard);
        let selection = choose(&self.cleaner.plan);
        self.cleaner.apply_selection(&selection, None, |_| {})
    }
}
