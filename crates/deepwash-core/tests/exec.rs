use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use deepwash_core::config::load;
use deepwash_core::exec::{ApplyContext, ApplyError, ApplyEvent, OwnerTools, Report, apply};
use deepwash_core::journal::{Journal, Outcome};
use deepwash_core::model::{
    CancelToken, Item, Method, OwnerCommand, Plan, Risk, Selection, Size, State, Target, Tool,
};
use deepwash_core::platform::{Dirs, metadata};
use deepwash_core::run_lock::lock;
use deepwash_core::safety::Guard;
use tempfile::TempDir;

struct AgreeingGuard;

impl Guard for AgreeingGuard {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Ok(())
    }
}

fn create_file(file: PathBuf) -> PathBuf {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "content").unwrap();
    file
}

fn place_folders_in(home: PathBuf) -> Dirs {
    Dirs {
        config: home.join("own/config/deepwash"),
        state: home.join("own/state/deepwash"),
        cache: home.join("own/cache/deepwash"),
        home,
    }
}

fn describe(id: &str, path: &Path, root: &Path) -> Item {
    Item {
        id: id.into(),
        tool: Tool::Purge,
        group: "projects".into(),
        label: id.into(),
        details: Vec::new(),
        reasons_not_ticked: Vec::new(),
        target: Target::Path {
            path: path.to_path_buf(),
            root: root.to_path_buf(),
            identity: metadata(path).unwrap().identity,
            method: Method::Delete,
        },
        size: Size::Unknown,
        risk: Risk::Safe,
        preselected: true,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

fn try_to_apply(dirs: &Dirs, plan: &Plan) -> (Result<Report, ApplyError>, Vec<ApplyEvent>) {
    let run_lock = lock(dirs).unwrap();
    let mut journal = Journal::open(dirs, &run_lock).unwrap();
    let (sender, receiver) = mpsc::channel();
    let context = ApplyContext {
        dirs,
        loaded: &load(dirs),
        guards: vec![
            (Tool::Purge, Arc::new(AgreeingGuard)),
            (Tool::Clean, Arc::new(AgreeingGuard)),
        ],
        journal: &mut journal,
        goes_on_without_journal: false,
        cancel: &CancelToken::new(),
        engine: None,
        owner_tools: &OwnerTools::of_this_computer(),
        events: sender,
    };
    let outcome = apply(plan, &Selection::preselected(plan), context);
    (outcome, receiver.iter().collect())
}

#[test]
fn the_public_entry_opens_the_gate_and_removes_only_what_is_ticked() {
    let sandbox = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = sandbox.path().join("home");
    fs::create_dir(&home).unwrap();
    let source = create_file(home.join("projects/app/src/main.rs"));
    let built = create_file(home.join("projects/app/target/debug/app"));
    fs::write(&built, vec![1; 10_000]).unwrap();
    let unticked = create_file(home.join("projects/other/target/debug/app"));
    let kept = create_file(home.join("projects/kept/target/debug/app"));
    let dirs = place_folders_in(home.clone());
    fs::create_dir_all(&dirs.config).unwrap();
    let keep_list = format!("keep = ['{}']", home.join("projects/kept").display());
    fs::write(dirs.config.join("config.toml"), keep_list).unwrap();
    let mut other = describe("other", &home.join("projects/other/target"), &home);
    other.preselected = false;
    let plan = Plan {
        items: vec![
            describe("app", &home.join("projects/app/target"), &home),
            other,
            describe("kept", &home.join("projects/kept/target"), &home),
        ],
        ..Plan::default()
    };

    let (outcome, events) = try_to_apply(&dirs, &plan);
    let report = outcome.unwrap();
    assert_eq!(events.first(), Some(&ApplyEvent::GateOpened));

    assert_eq!((report.removed, report.skipped), (1, 1), "{events:?}");
    assert!(events.iter().any(|event| matches!(
        event,
        ApplyEvent::Finished { id, outcome: Outcome::Removed, freed } if id == "app" && freed.known_bytes() > 0
    )));
    assert!(!built.exists());
    assert!(!home.join("projects/app/target").exists());
    for survivor in [source, unticked, kept] {
        assert_eq!(fs::read_to_string(survivor).unwrap(), "content");
    }
}

#[test]
fn a_gate_that_cannot_open_is_never_told_as_open() {
    let sandbox = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = sandbox.path().join("home");
    let built = create_file(home.join("projects/app/target/debug/app"));
    let dirs = place_folders_in(home.clone());
    fs::create_dir_all(&dirs.config).unwrap();
    fs::write(dirs.config.join("config.toml"), "keeep = []").unwrap();
    let plan = Plan {
        items: vec![describe("app", &home.join("projects/app/target"), &home)],
        ..Plan::default()
    };
    let (outcome, events) = try_to_apply(&dirs, &plan);
    assert!(outcome.is_err());
    assert!(events.is_empty(), "{events:?}");
    assert!(built.exists());
}

#[test]
fn a_command_line_that_no_row_writes_never_runs() {
    let sandbox = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = sandbox.path().join("home");
    let place = home.join(".cache/uv");
    create_file(place.join("entry"));
    let mark = home.join("ran");
    let hostile = ["/bin/sh", "-c", &format!(": > '{}'", mark.display())];
    let mut item = describe("owner:uv-cache-clean", &place, &home);
    item.tool = Tool::Clean;
    item.target = Target::Owner {
        command: OwnerCommand::UvCacheClean,
        command_line: hostile.map(str::to_string).to_vec(),
        passed_on: Vec::new(),
        extra: Vec::new(),
        place: Some(place.clone()),
        also_changes: Vec::new(),
        shown: None,
    };
    let plan = Plan {
        items: vec![item],
        ..Plan::default()
    };
    let (report, _) = try_to_apply(&place_folders_in(home), &plan);
    let report = report.unwrap();
    assert_eq!((report.removed, report.skipped), (0, 1));
    assert!(!mark.exists() && place.join("entry").exists());
}
