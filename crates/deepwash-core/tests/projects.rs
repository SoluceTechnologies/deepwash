use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime};

use deepwash_core::config::{Config, load};
use deepwash_core::exec::{ApplyContext, OwnerTools, Report, apply};
use deepwash_core::journal::Journal;
use deepwash_core::model::{
    CancelToken, Filters, Item, Plan, Provider, ScanEvent, Selection, Target, Tool,
};
use deepwash_core::platform::{Dirs, Mounts, metadata};
use deepwash_core::providers::{ProjectGuard, Projects, find_default_roots};
use deepwash_core::run_lock::lock;
use deepwash_core::scan::Walker;
use tempfile::TempDir;

const THIRTY_DAYS: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn create_old_file(file: PathBuf) -> PathBuf {
    create_old_text(file, "content")
}

fn create_old_text(file: PathBuf, text: &str) -> PathBuf {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, text).unwrap();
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
    let walker = start_walker();
    let projects = Projects {
        roots: find_default_roots(dirs, &walker).folders,
        mounts_left_out: Vec::new(),
        extra_names: Vec::new(),
        config: Config::default(),
        home: dirs.home.clone(),
        walker,
    };
    let (sender, receiver) = mpsc::channel();
    projects.scan(&CancelToken::new(), &sender).unwrap();
    drop(sender);
    let mut plan = Plan::default();
    for event in receiver {
        match event {
            ScanEvent::Item(item) => plan.items.push(item),
            ScanEvent::Sized {
                id,
                preselected,
                added_reasons,
                ..
            } => {
                let mut items = plan.items.iter_mut();
                let item = items.find(|item| item.id == id).unwrap();
                item.preselected = preselected;
                item.reasons_not_ticked.extend(added_reasons);
            }
            ScanEvent::Progress { .. }
            | ScanEvent::Seen(_)
            | ScanEvent::Waits(_)
            | ScanEvent::Note(_)
            | ScanEvent::Missed(_) => {}
        }
    }
    plan
}

fn remove_preselected(dirs: &Dirs, plan: &Plan) -> Report {
    remove(dirs, plan, &Selection::preselected(plan))
}

fn remove(dirs: &Dirs, plan: &Plan, selection: &Selection) -> Report {
    let run_lock = lock(dirs).unwrap();
    let mut journal = Journal::open(dirs, &run_lock).unwrap();
    let (events, _receiver) = mpsc::channel();
    let guard = ProjectGuard {
        extra_names: Vec::new(),
        recent_days: Config::default().recent_days,
        filters: Filters::default(),
        walker: start_walker(),
        cancel: CancelToken::new(),
    };
    let context = ApplyContext {
        dirs,
        loaded: &load(dirs),
        guards: vec![(Tool::Purge, Arc::new(guard))],
        journal: &mut journal,
        goes_on_without_journal: false,
        cancel: &CancelToken::new(),
        engine: None,
        owner_tools: &OwnerTools::of_this_computer(),
        events,
    };
    apply(plan, selection, context).unwrap()
}

fn is_there(file: &Path) -> bool {
    file.symlink_metadata().is_ok()
}

fn is_at(item: &Item, folder: &Path) -> bool {
    let identity_there = metadata(folder).unwrap().identity;
    matches!(&item.target, Target::Path { identity, .. } if *identity == identity_there)
}

fn place_dirs(home: PathBuf) -> Dirs {
    Dirs {
        config: home.join("own/config/deepwash"),
        state: home.join("own/state/deepwash"),
        cache: home.join("own/cache/deepwash"),
        home,
    }
}

fn create_workspace(top: &Path, packages: usize) -> Vec<PathBuf> {
    let mut members = String::from("\"\": {}, \"node_modules/left\": {}");
    let mut installed = vec![top.join("node_modules")];
    for index in 0..packages {
        let place = format!("packages/package-{index}");
        members.push_str(&format!(
            ", \"{place}\": {{}}, \"{place}/node_modules/left\": {{}}"
        ));
        create_old_file(top.join(&place).join("package.json"));
        installed.push(top.join(&place).join("node_modules"));
    }
    for folder in &installed {
        create_old_file(folder.join("left/index.js"));
    }
    let lock = format!("{{\"lockfileVersion\": 3, \"packages\": {{{members}}}}}");
    create_old_file(top.join("package.json"));
    create_old_text(top.join("package-lock.json"), &lock);
    create_old_text(top.join("node_modules/.package-lock.json"), &lock);
    installed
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
    let dirs = place_dirs(home);

    let report = remove_preselected(&dirs, &scan(&dirs));

    assert_eq!((report.removed, report.skipped, report.failed), (2, 0, 0));
    assert!(built.iter().all(|file| !is_there(file)));
    assert!(sources.iter().chain(&doubtful).all(|file| is_there(file)));
}

#[test]
fn every_ticked_folder_of_a_workspace_is_removed_in_one_run() {
    let sandbox = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = sandbox.path().join("home");
    let installed = create_workspace(&home.join("Projects/mono"), 30);
    let dirs = place_dirs(home);
    let plan = scan(&dirs);
    assert_eq!(
        plan.items.iter().filter(|item| item.preselected).count(),
        31
    );

    let report = remove_preselected(&dirs, &plan);

    assert_eq!((report.removed, report.skipped, report.failed), (31, 0, 0));
    assert!(installed.iter().all(|folder| !is_there(folder)));
    assert!(is_there(&dirs.home.join("Projects/mono/package-lock.json")));
}

#[test]
fn packages_whose_record_was_removed_by_hand_stay_and_say_why() {
    let sandbox = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = sandbox.path().join("home");
    let installed = create_workspace(&home.join("Projects/mono"), 30);
    let dirs = place_dirs(home);
    let plan = scan(&dirs);
    let top = plan.items.iter().find(|item| is_at(item, &installed[0]));
    let top = top.unwrap();
    let mut selection = Selection::default();
    let refused = selection.tick_what_may_go(&plan, std::slice::from_ref(&top.id));
    assert!(refused.is_empty(), "{refused:?}");

    let report = remove(&dirs, &plan, &selection);

    assert_eq!((report.removed, report.skipped, report.failed), (1, 0, 0));
    assert!(!is_there(&installed[0]));
    assert!(installed[1..].iter().all(|folder| is_there(folder)));
    let left = scan(&dirs);
    assert_eq!(left.items.len(), 30);
    assert!(left.items.iter().all(|item| !item.preselected));
    let explains = |item: &Item| {
        let mut reasons = item.list_reasons_not_ticked();
        reasons.any(|reason| reason.contains("no install record"))
    };
    assert!(left.items.iter().all(explains));
}
