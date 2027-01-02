use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::made_up_disk::MadeUpDisk;
use crate::exec::OwnerTools;
use crate::model::{CancelToken, Filters, Item, Plan, PlanRecorder, ProviderError, State};
use crate::platform::{Dirs, MadeUpProgram, Mounts, RunningPrograms, resolve_path};
use crate::providers::caches::surroundings::Surroundings;
use crate::providers::caches::unknown_folders::SMALLEST_UNKNOWN_FOLDER;
use crate::providers::{CacheGuard, Caches};
use crate::rules::RuleBook;
use crate::safety::System;
use crate::safety::tests::fixtures::create_mount_table;
use crate::scan::Walker;

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub const TOOL: &str = "paths.linux = ['~/.cache/tool']";

pub fn read_book(rules: &[String]) -> &'static RuleBook {
    let book = RuleBook::read(&[("rules/made-up.toml", &rules.concat())]);
    Box::leak(Box::new(book.unwrap_or_else(|error| panic!("{error}"))))
}

pub fn write_rule(id: &str, lines: &str) -> String {
    let risk = if lines.contains("risk = ") {
        ""
    } else {
        "risk = 'safe'\n"
    };
    format!(
        "[[rule]]\nid = '{id}'\nname = 'Cache of {id}'\nfamily = 'dev'\n{risk}\
         source = 'https://example.org/cache'\n{lines}\n"
    )
}

pub struct Workshop {
    sandbox: TempDir,
    pub home: PathBuf,
    pub shown_home: PathBuf,
    pub system: System,
    pub variables: Vec<(&'static str, OsString)>,
    pub programs: Vec<MadeUpProgram>,
    pub waiting_programs: Vec<MadeUpProgram>,
    pub are_programs_unknown: bool,
    pub disk: MadeUpDisk,
    pub rules: &'static RuleBook,
    pub filters: Filters,
    pub mounts: Arc<Mounts>,
    pub owner_tools: OwnerTools,
    pub smallest_unknown_folder: u64,
}

impl Workshop {
    pub fn new(rules: &[(&str, &str)]) -> Self {
        let rules: Vec<String> = rules
            .iter()
            .map(|(id, lines)| write_rule(id, lines))
            .collect();
        Self::with_book(read_book(&rules), System::Linux)
    }

    pub fn with_book(rules: &'static RuleBook, system: System) -> Self {
        let sandbox = TempDir::new().unwrap();
        let home = resolve_path(sandbox.path()).unwrap().join("home");
        fs::create_dir(&home).unwrap();
        Self {
            owner_tools: OwnerTools::in_folder(&sandbox.path().join("system")),
            sandbox,
            shown_home: home.clone(),
            home,
            system,
            variables: Vec::new(),
            programs: Vec::new(),
            waiting_programs: Vec::new(),
            are_programs_unknown: false,
            disk: MadeUpDisk::default(),
            rules,
            filters: Filters::default(),
            mounts: create_mount_table(&[]),
            smallest_unknown_folder: SMALLEST_UNKNOWN_FOLDER,
        }
    }

    pub fn outside(&self, relative: &str) -> PathBuf {
        join(&resolve_path(self.sandbox.path()).unwrap(), relative)
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        join(&self.home, relative)
    }

    pub fn write(&self, relative: &str) -> PathBuf {
        write_aged_file(&self.path(relative), 30)
    }

    pub fn set_variable(&mut self, name: &'static str, value: impl Into<OsString>) {
        self.variables.retain(|(known, _)| *known != name);
        self.variables.push((name, value.into()));
    }

    pub fn dirs(&self) -> Dirs {
        Dirs {
            home: self.shown_home.clone(),
            config: self.shown_home.join(".config/deepwash"),
            state: self.shown_home.join(".local/state/deepwash"),
            cache: self.shown_home.join(".cache/deepwash"),
        }
    }

    pub fn walker(&self) -> Arc<Walker> {
        Arc::new(Walker::new(Some(4), Arc::clone(&self.mounts)).unwrap())
    }

    pub fn caches(&self) -> Caches {
        Caches {
            rules: self.rules,
            dirs: self.dirs(),
            walker: self.walker(),
        }
    }

    pub fn guard(&self) -> CacheGuard {
        CacheGuard {
            rules: self.rules,
            dirs: self.dirs(),
            filters: self.filters,
            walker: self.walker(),
            cancel: CancelToken::new(),
        }
    }

    pub fn with_surroundings<T>(&self, act: impl FnOnce(&Surroundings) -> T) -> T {
        let find_variable = |wanted: &str| {
            let mut variables = self.variables.iter();
            let found = variables.find(|(name, _)| *name == wanted);
            found.map(|(_, value)| value.clone())
        };
        let read_programs = || {
            let known = RunningPrograms::make_up(&self.programs, &self.waiting_programs);
            (!self.are_programs_unknown).then_some(known)
        };
        act(&Surroundings {
            system: self.system,
            variables: &find_variable,
            disk: &self.disk,
            mounts: &self.mounts,
            read_programs: &read_programs,
            owner_tools: self.owner_tools.clone(),
            smallest_unknown_folder: self.smallest_unknown_folder,
        })
    }

    pub fn try_to_scan(&self, cancel: &CancelToken) -> (Result<(), ProviderError>, Plan) {
        let (sender, receiver) = mpsc::channel();
        let result = self
            .with_surroundings(|surroundings| self.caches().scan_in(surroundings, cancel, &sender));
        drop(sender);
        let (mut plan, mut recorder) = (Plan::default(), PlanRecorder::default());
        for event in receiver {
            if let crate::model::ScanEvent::Item(item) = &event {
                assert!(!item.preselected, "{} is ticked too early", item.id);
            }
            recorder.record(&mut plan, event);
        }
        (result, plan)
    }

    pub fn scan(&self) -> Plan {
        let (result, plan) = self.try_to_scan(&CancelToken::new());
        result.unwrap();
        plan
    }

    pub fn list_found(&self) -> Vec<String> {
        self.list_places(&self.scan())
    }

    pub fn list_places(&self, plan: &Plan) -> Vec<String> {
        let places = plan.items.iter().map(|item| self.shorten(item));
        let mut places: Vec<String> = places.collect();
        places.sort_unstable();
        places
    }

    fn shorten(&self, item: &Item) -> String {
        let path = item.find_path().unwrap();
        let outside = self.outside("");
        let (folder, sign) = match path.strip_prefix(&self.home) {
            Ok(below) => (below, ""),
            Err(_) => (path.strip_prefix(outside).unwrap(), "outside/"),
        };
        format!("{sign}{}", folder.to_str().unwrap().replace('\\', "/"))
    }

    pub fn ask_guard(&self, item: &Item) -> Result<(), String> {
        self.with_surroundings(|surroundings| self.guard().check(item, surroundings))
            .map_err(|objection| objection.to_string())
    }

    pub fn refuse(&self, item: &Item, expected: &str) {
        let reason = self.ask_guard(item).unwrap_err();
        assert!(reason.contains(expected), "{expected}: {reason}");
    }

    pub fn find_only(&self) -> Item {
        let plan = self.scan();
        assert_eq!(plan.items.len(), 1, "{:#?}", self.list_places(&plan));
        plan.items.into_iter().next().unwrap()
    }

    pub fn find(&self, plan: &Plan, relative: &str) -> Item {
        let mut items = plan.items.iter();
        let found = items.find(|item| self.shorten(item) == relative);
        found
            .unwrap_or_else(|| panic!("{relative}: {:?}", self.list_places(plan)))
            .clone()
    }
}

pub fn explain_skip(item: &Item) -> &str {
    match &item.state {
        State::Skipped(reason) => &reason.text,
        state => panic!("{} is {state:?}", item.id),
    }
}

pub fn find_detail<'item>(item: &'item Item, name: &str) -> Option<&'item str> {
    let mut details = item.details.iter();
    let (_, value) = details.find(|(key, _)| key == name)?;
    Some(value)
}

pub fn list_reasons(item: &Item) -> Vec<&str> {
    item.list_reasons_not_ticked().collect()
}

pub fn write_aged_file(file: &Path, age_in_days: u32) -> PathBuf {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut created = File::create(file).unwrap();
    created.write_all(b"content").unwrap();
    created.set_modified(tell_age(age_in_days)).unwrap();
    file.to_path_buf()
}

pub fn set_age(file: &Path, days: u32) {
    let file = File::options().write(true).open(file).unwrap();
    file.set_modified(tell_age(days)).unwrap();
}

fn tell_age(days: u32) -> SystemTime {
    SystemTime::now() - ONE_DAY * days
}

fn join(folder: &Path, relative: &str) -> PathBuf {
    let names = relative.split('/').filter(|name| !name.is_empty());
    names.fold(folder.to_path_buf(), |path, name| path.join(name))
}
