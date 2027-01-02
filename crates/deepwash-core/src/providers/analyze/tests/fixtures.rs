use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::model::{CancelToken, Item};
use crate::platform::RunningPrograms;
use crate::providers::analyze::{AnalyzeGuard, Marked, plan_removal};
use crate::safety::Guard;
use crate::safety::tests::fixtures::{TemporaryHome, create_mount_table};
use crate::scan::{Exploration, Walker};
use crate::test_git::run_git;

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Scene {
    pub home: TemporaryHome,
    pub walker: Arc<Walker>,
    pub cancel: CancelToken,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            home: TemporaryHome::new(),
            walker: start_walker(),
            cancel: CancelToken::new(),
        }
    }

    pub fn write(&self, relative: &str, text: &str, days: u32) -> PathBuf {
        let file = self.home.create_file(relative);
        fs::write(&file, text).unwrap();
        set_age(&file, days);
        file
    }

    pub fn git(&self, relative: &str, arguments: &[&str]) {
        run_git(&self.home.path(relative), arguments);
    }

    pub fn commit_everything(&self, relative: &str) {
        self.git(relative, &["init", "-q", "--template="]);
        self.git(relative, &["add", "--all"]);
        self.git(relative, &["commit", "-q", "-m", "first"]);
    }

    pub fn mark(&self, relative: &str) -> Marked {
        mark_in(&self.home, relative)
    }

    pub fn guard(&self, marked: &[Marked]) -> AnalyzeGuard {
        AnalyzeGuard {
            walker: Arc::clone(&self.walker),
            cancel: self.cancel.clone(),
            ..guard_of(marked)
        }
    }

    pub fn describe(&self, mark: &Marked) -> Item {
        let mut plan = plan_removal(&self.home.dirs.home, std::slice::from_ref(mark));
        plan.items.remove(0)
    }

    pub fn ask(&self, mark: &Marked) -> Result<(), String> {
        self.guard(std::slice::from_ref(mark))
            .still_ok(&self.describe(mark))
    }

    pub fn assert_refused(&self, mark: &Marked, expected: &str) {
        let reason = self.ask(mark).unwrap_err();
        assert!(reason.contains(expected), "{reason}");
    }
}

pub fn check_with(
    scene: &Scene,
    mark: &Marked,
    read_programs: &dyn Fn() -> Option<RunningPrograms>,
) -> Result<(), String> {
    let guard = scene.guard(std::slice::from_ref(mark));
    let checked = guard.check(&scene.describe(mark), read_programs);
    checked.map(|_| ())
}

fn start_walker() -> Arc<Walker> {
    Arc::new(Walker::new(Some(4), create_mount_table(&[])).unwrap())
}

pub fn mark_in(home: &TemporaryHome, relative: &str) -> Marked {
    let exploration = Exploration::new(home.dirs.home.clone());
    let tree = exploration.share_tree();
    start_walker().explore(exploration, &CancelToken::new());
    let path = home.path(relative);
    let entry = tree.look_again(&path).unwrap();
    Marked::describe(&path, &entry).unwrap()
}

pub fn guard_of(marked: &[Marked]) -> AnalyzeGuard {
    AnalyzeGuard {
        marked: marked.into(),
        walker: start_walker(),
        cancel: CancelToken::new(),
    }
}

pub fn set_age(file: &Path, days: u32) {
    let file = File::options().write(true).open(file).unwrap();
    let date = SystemTime::now() - ONE_DAY * days;
    file.set_modified(date).unwrap();
}
