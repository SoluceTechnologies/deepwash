use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime};

use deepwash_core::config::{Config, load};
use deepwash_core::exec::{ApplyContext, Report, apply};
use deepwash_core::journal::Journal;
use deepwash_core::model::{CancelToken, Plan, Provider, ScanEvent, Selection, Tool};
use deepwash_core::platform::{Dirs, Mounts};
use deepwash_core::providers::{ProjectGuard, Projects, default_roots};
use deepwash_core::run_lock::lock;
use deepwash_core::scan::Walker;
use tempfile::TempDir;

const THIRTY_DAYS: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn create_old_file(file: PathBuf) -> PathBuf {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "content").unwrap();
    let opened = File::options().write(true).open(&file).unwrap();
    opened
        .set_modified(SystemTime::now() - THIRTY_DAYS)
        .unwrap();
    file
}

fn start_walker() -> Arc<Walker> {
    let mounts = Arc::new(Mounts::load().unwrap());
    Arc::new(Walker::new(None, mounts).unwrap())
}

fn scan(dirs: &Dirs) -> Plan {
    let projects = Projects {
        roots: default_roots(dirs),
        extra_names: Vec::new(),
        config: Config::default(),
        home: dirs.home.clone(),
        walker: start_walker(),
    };
    let (sender, receiver) = mpsc::channel();
    projects.scan(&CancelToken::new(), &sender).unwrap();
    drop(sender);
    let mut plan = Plan::default();
    for event in receiver {
        match event {
            ScanEvent::Item(item) => plan.items.push(item),
            ScanEvent::Sized {
                id, preselected, ..
            } => {
                let mut items = plan.items.iter_mut();
                items.find(|item| item.id == id).unwrap().preselected = preselected;
            }
            ScanEvent::Progress { .. } | ScanEvent::Note(_) => {}
        }
    }
    plan
}

fn remove_preselected(dirs: &Dirs, plan: &Plan) -> Report {
    let run_lock = lock(dirs).unwrap();
    let mut journal = Journal::open(dirs, &run_lock).unwrap();
    let (events, _receiver) = mpsc::channel();
    let guard = ProjectGuard {
        extra_names: Vec::new(),
        recent_days: Config::default().recent_days,
        walker: start_walker(),
        cancel: CancelToken::new(),
    };
    let context = ApplyContext {
        dirs,
        loaded: &load(dirs),
        guards: vec![(Tool::Purge, Arc::new(guard))],
        journal: &mut journal,
        cancel: &CancelToken::new(),
        engine: None,
        events,
    };
    apply(plan, &Selection::preselected(plan), context).unwrap()
}

fn is_there(file: &Path) -> bool {
    file.symlink_metadata().is_ok()
}

#[test]
fn old_build_output_is_removed_and_everything_else_stays() {
    let sandbox = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = sandbox.path().join("home");
    let create = |place: &str| create_old_file(home.join(place));
    let sources = [
        "Projects/app/Cargo.toml",
        "Projects/app/src/main.rs",
        "Projects/web/package.json",
        "Projects/web/src/index.js",
        "Projects/notes/target/chapter.txt",
    ]
    .map(create);
    let doubtful = ["Projects/web/node_modules/left/index.js"].map(create);
    let built = ["Projects/app/target/debug/app", "Projects/web/.next/page"].map(create);
    let dirs = Dirs {
        config: home.join("own/config/deepwash"),
        state: home.join("own/state/deepwash"),
        cache: home.join("own/cache/deepwash"),
        home,
    };

    let report = remove_preselected(&dirs, &scan(&dirs));

    assert_eq!((report.removed, report.skipped, report.failed), (2, 0, 0));
    assert!(built.iter().all(|file| !is_there(file)));
    assert!(sources.iter().chain(&doubtful).all(|file| is_there(file)));
}
