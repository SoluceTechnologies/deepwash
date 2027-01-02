use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::Workshop;
use crate::exec::apply::owner_items::explain;
use crate::exec::owner::OwnerError;
use crate::exec::owner_fixtures::{AGREEING_SUDO, MadeUpSystem};
use crate::journal::Outcome;
use crate::model::{Item, OwnerCommand, Selection, Size, Tool};
use crate::safety::Guard;
use crate::safety::tests::fixtures::{AgreeingGuard, describe_command};

const ARCHIVES: &str = "var/cache/apt/archives";

struct GuardThatRefuses(&'static str);

impl Guard for GuardThatRefuses {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        if item.id.contains(self.0) {
            return Err("its program runs".into());
        }
        Ok(())
    }
}

struct Cleaning {
    workshop: Workshop,
    system: MadeUpSystem,
}

impl Cleaning {
    fn new() -> Self {
        let mut workshop = Workshop::new();
        let root = workshop.home.outer_folder().join("system");
        let system = MadeUpSystem::at(&root, &workshop.home.dirs.home);
        workshop.owner_tools = system.tools();
        workshop.guard_tool_with(Tool::Clean, AgreeingGuard);
        system.add_system_program("sudo", AGREEING_SUDO);
        Self { workshop, system }
    }

    fn with_uv_and_apt() -> Self {
        let mut cleaning = Self::new();
        cleaning.add_uv("echo uv >> order; /bin/rm -r \"$4\"");
        cleaning.add_apt("echo apt >> order; /bin/rm \"${2#*=}/package\"");
        cleaning
    }

    fn add_uv(&mut self, script: &str) -> PathBuf {
        let cache = self.system.in_home(".cache/uv");
        self.system.fill(&cache, 20_000);
        self.system.add_user_program("uv", script);
        self.add(OwnerCommand::UvCacheClean);
        cache
    }

    fn add_apt(&mut self, script: &str) -> PathBuf {
        let archives = self.system.in_root(ARCHIVES);
        self.system.fill(&archives, 20_000);
        self.system.add_system_program("apt-get", script);
        self.add(OwnerCommand::AptClean);
        archives
    }

    fn add(&mut self, command: OwnerCommand) {
        for target in self.system.offer(command).unwrap() {
            self.workshop.add_item(Item {
                id: format!("owner:{}", command.name()),
                label: format!("label of {}", command.name()),
                ..describe_command(target)
            });
        }
    }

    fn add_cache(&mut self, folder: &Path) {
        let item = self.workshop.home.describe(folder);
        self.workshop.add_item(Item {
            id: folder.to_str().unwrap().into(),
            tool: Tool::Clean,
            ..item
        });
    }
}

#[test]
fn commands_run_one_by_one_after_the_folders() {
    let mut cleaning = Cleaning::with_uv_and_apt();
    let other = cleaning.system.in_home(".cache/other");
    cleaning.system.fill(&other, 10);
    cleaning.add_cache(&other);
    let applied = cleaning.workshop.apply_everything();
    assert_eq!(applied.report.removed, 3, "{:?}", applied.outcomes);
    assert_eq!(
        applied.list_started(),
        [
            other.to_str().unwrap(),
            "owner:uv-cache-clean",
            "owner:apt-clean"
        ]
    );
    assert_eq!(cleaning.system.read("order"), "uv\napt\n");
    let (_, freed) = &applied.outcomes["owner:uv-cache-clean"];
    assert!(matches!(freed, Size::Exact(20_000..)), "{freed:?}");
}

#[test]
fn a_command_that_would_empty_a_kept_folder_is_refused() {
    for kept in [".cache/uv", ".cache", ".cache/uv/archive"] {
        let mut cleaning = Cleaning::with_uv_and_apt();
        fs::create_dir_all(cleaning.system.in_home(".cache/uv/archive")).unwrap();
        cleaning.workshop.keep = vec![cleaning.system.in_home(kept)];
        let applied = cleaning.workshop.apply_everything();
        let reason = applied.explain_skip("owner:uv-cache-clean");
        assert!(reason.contains("keep list"), "{kept}: {reason}");
        assert_eq!(cleaning.system.read("order"), "apt\n");
    }
}

#[test]
fn a_command_that_also_changes_a_kept_folder_is_refused() {
    let mut cleaning = Cleaning::new();
    let store = cleaning.system.in_home(".local/share/pnpm/store");
    cleaning.system.fill(&store, 10);
    let metadata = cleaning.system.in_home(".cache/pnpm");
    cleaning.system.fill(&metadata, 10);
    cleaning
        .system
        .add_user_program("pnpm", "echo pnpm >> order");
    cleaning.add(OwnerCommand::PnpmStorePrune);
    cleaning.workshop.keep = vec![metadata];
    let applied = cleaning.workshop.apply_everything();
    let reason = applied.explain_skip("owner:pnpm-store-prune");
    assert!(reason.contains("keep list"), "{reason}");
    assert_eq!(cleaning.system.read("order"), "");
}

#[test]
fn a_command_that_changes_an_excluded_folder_is_refused() {
    for excluded in ["", "/uv", "/uv/archive"] {
        for through_a_link in [false, true] {
            if through_a_link && excluded.is_empty() {
                continue;
            }
            let mut cleaning = Cleaning::with_uv_and_apt();
            fs::create_dir_all(cleaning.system.in_home(".cache/uv/archive")).unwrap();
            let linked = cleaning.system.in_home(".linked");
            symlink(cleaning.system.in_home(".cache"), &linked).unwrap();
            let start = if through_a_link { ".linked" } else { ".cache" };
            let folder = cleaning.system.in_home(&format!("{start}{excluded}"));
            cleaning.add_cache(&folder);
            let plan = &cleaning.workshop.plan;
            let id = folder.to_str().unwrap().to_string();
            let mut selection = Selection::preselected(plan);
            selection.apply_flags(plan, &[], &[id]).unwrap();
            let uv = plan.items.iter().find(|item| item.id.contains("uv-cache"));
            assert_eq!(selection.holds(uv.unwrap()), through_a_link, "{folder:?}");
            let workshop = &cleaning.workshop;
            let applied = workshop.apply_selection(&selection, None, |_| {});
            if through_a_link {
                let reason = applied.explain_skip("owner:uv-cache-clean");
                assert!(reason.contains("which is excluded"), "{reason}");
            }
            assert_eq!(cleaning.system.read("order"), "apt\n");
        }
    }
}

#[test]
fn a_command_waits_for_what_stays_in_its_folder() {
    let mut cleaning = Cleaning::new();
    let cache = cleaning.add_uv("echo uv >> order");
    let inside = cache.join("simple");
    cleaning.system.fill(&inside, 10);
    cleaning.add_cache(&inside);
    cleaning
        .workshop
        .guard_tool_with(Tool::Clean, GuardThatRefuses(".cache"));
    let applied = cleaning.workshop.apply_everything();
    let reason = applied.explain_skip("owner:uv-cache-clean");
    assert!(reason.contains("which stayed"), "{reason}");
    assert_eq!(cleaning.system.read("order"), "");
}

#[test]
fn the_sandbox_refuses_every_owner_command() {
    let mut cleaning = Cleaning::with_uv_and_apt();
    cleaning.workshop.sandbox = Some(cleaning.workshop.home.outer_folder().to_path_buf());
    let applied = cleaning.workshop.apply_everything();
    assert_eq!(applied.report.skipped, 2);
    assert_eq!(cleaning.system.read("order"), "");
}

#[test]
fn a_command_without_a_guard_or_with_a_refusal_of_its_guard_does_not_run() {
    let mut cleaning = Cleaning::with_uv_and_apt();
    cleaning
        .workshop
        .guard_tool_with(Tool::Purge, AgreeingGuard);
    let applied = cleaning.workshop.apply_everything();
    let reason = applied.explain_skip("owner:uv-cache-clean");
    assert!(reason.contains("no check is registered"), "{reason}");
    let guard = GuardThatRefuses("owner:uv");
    cleaning.workshop.guard_tool_with(Tool::Clean, guard);
    let applied = cleaning.workshop.apply_everything();
    let reason = applied.explain_skip("owner:uv-cache-clean");
    assert!(reason.contains("its program runs"), "{reason}");
    assert_eq!(cleaning.system.read("order"), "apt\n");
}

#[test]
fn the_journal_holds_the_command_before_it_runs() {
    let mut cleaning = Cleaning::new();
    let journal = cleaning.workshop.journal_file();
    let script = format!("/bin/cp '{}' seen", journal.display());
    cleaning.add_uv(&script);
    let words = cleaning.workshop.plan.items[0].target.clone();
    let words = words.find_command_line().unwrap();
    let applied = cleaning.workshop.apply_everything();
    assert_eq!(*applied.outcome("owner:uv-cache-clean"), Outcome::Removed);
    let seen: serde_json::Value = serde_json::from_str(&cleaning.system.read("seen")).unwrap();
    assert_eq!(seen["phase"], "begin");
    assert_eq!(seen["kind"], "command");
    assert_eq!(seen["command"], serde_json::json!(words));
}

#[test]
fn cancel_does_not_cut_a_command_and_reports_the_others() {
    let mut cleaning = Cleaning::new();
    cleaning.add_uv(
        "true > started; while [ ! -e cancelled ]; do /bin/sleep 0.01; done; echo uv >> order",
    );
    cleaning.add_apt("echo apt >> order");
    let cancel = cleaning.workshop.cancel.clone();
    let root = cleaning.system.root.clone();
    let waiter = thread::spawn(move || {
        let gives_up = Instant::now() + Duration::from_secs(20);
        while !root.join("started").exists() && Instant::now() < gives_up {
            thread::sleep(Duration::from_millis(5));
        }
        cancel.cancel();
        fs::write(root.join("cancelled"), "").unwrap();
    });
    let applied = cleaning.workshop.apply_everything();
    waiter.join().unwrap();
    assert_eq!(*applied.outcome("owner:uv-cache-clean"), Outcome::Removed);
    let reason = applied.explain_skip("owner:apt-clean");
    assert!(reason.contains("cancelled"), "{reason}");
    assert!(applied.report.cancelled);
    assert_eq!(cleaning.system.read("order"), "uv\n");
}

#[test]
fn a_failed_command_stops_no_other_one_and_freed_an_unknown_size() {
    let mut cleaning = Cleaning::new();
    cleaning.add_uv("echo broken >&2; exit 2");
    cleaning.add_apt("echo apt >> order");
    let applied = cleaning.workshop.apply_everything();
    let (outcome, freed) = &applied.outcomes["owner:uv-cache-clean"];
    assert!(matches!(outcome, Outcome::Failed(reason) if reason.contains("broken")));
    assert_eq!(*freed, Size::Unknown);
    assert_eq!(*applied.outcome("owner:apt-clean"), Outcome::Removed);
}

#[test]
fn a_program_that_is_gone_or_changed_its_place_is_not_run() {
    let cleaning = Cleaning::with_uv_and_apt();
    fs::remove_file(cleaning.system.in_root("user-bin/uv")).unwrap();
    let applied = cleaning.workshop.apply_everything();
    let reason = applied.explain_skip("owner:uv-cache-clean");
    assert!(
        reason.contains("no longer the one that was shown"),
        "{reason}"
    );
}

#[test]
fn only_a_command_that_surely_did_not_start_left_everything() {
    let program = || String::from("uv");
    let limit = Duration::from_secs(600);
    for (error, is_known) in [
        (OwnerError::Changed, true),
        (OwnerError::from_end("uv", Some(2), "", ""), false),
        (
            OwnerError::TooSlow {
                program: program(),
                limit,
            },
            false,
        ),
        (
            OwnerError::Lost {
                program: program(),
                cause: "no answer".into(),
            },
            false,
        ),
        (
            OwnerError::NotStarted {
                program: program(),
                cause: "no memory".into(),
            },
            true,
        ),
    ] {
        let unfinished = explain(error);
        let freed = if is_known {
            Size::Exact(0)
        } else {
            Size::Unknown
        };
        assert_eq!(unfinished.freed, freed, "{unfinished:?}");
        assert_ne!(unfinished.outcome, Outcome::Removed);
    }
}
