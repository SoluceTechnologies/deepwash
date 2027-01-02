use std::fs;
use std::os::unix::fs::symlink;

use super::cleaning::{Cleaning, GuardThatRefuses};
use crate::exec::apply::excluded::refuse_what_is_excluded;
use crate::model::{Item, OwnerCommand, Plan, Selection, Target, Tool};
use crate::safety::tests::fixtures::{AgreeingGuard, create_mount_table, describe_command};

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
fn a_command_that_also_changes_a_kept_folder_is_refused_also_through_a_link() {
    for is_linked in [false, true] {
        for keeps_the_link in [false, true] {
            let mut cleaning = Cleaning::new();
            let store = cleaning.system.in_home(".local/share/pnpm/store");
            cleaning.system.fill(&store, 10);
            let metadata = cleaning.system.in_home(".cache/pnpm");
            let mut kept = metadata.clone();
            if is_linked {
                let real = cleaning.system.in_home(".data/precious");
                cleaning.system.fill(&real, 10);
                fs::create_dir_all(metadata.parent().unwrap()).unwrap();
                symlink(&real, &metadata).unwrap();
                if !keeps_the_link {
                    kept = real;
                }
            } else {
                cleaning.system.fill(&metadata, 10);
            }
            let script = "echo pnpm >> order";
            cleaning.system.add_user_program("pnpm", script);
            cleaning.add(OwnerCommand::PnpmStorePrune);
            cleaning.workshop.keep = vec![kept];
            let applied = cleaning.workshop.apply_everything();
            let reason = applied.explain_skip("owner:pnpm-store-prune");
            assert!(reason.contains("keep list"), "{reason}");
            assert_eq!(cleaning.system.read("order"), "");
        }
    }
}

#[test]
fn a_cache_that_leads_to_a_protected_folder_is_never_emptied() {
    for protected in ["Documents", ".ssh", ""] {
        let mut cleaning = Cleaning::new();
        let real = cleaning.system.in_home(protected);
        cleaning.system.fill(&real, 10);
        let cache = cleaning.system.in_home(".cache/uv");
        fs::create_dir_all(cache.parent().unwrap()).unwrap();
        symlink(&real, &cache).unwrap();
        cleaning
            .system
            .add_user_program("uv", "echo uv >> order; /bin/rm -r \"$4\"");
        cleaning.add(OwnerCommand::UvCacheClean);
        let applied = cleaning.workshop.apply_everything();
        let reason = applied.explain_skip("owner:uv-cache-clean");
        assert!(reason.contains("Deepwash never removes"), "{reason}");
        assert!(real.join("package").exists(), "{protected}");
    }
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
fn the_sandbox_refuses_every_command_whose_program_is_outside_of_it() {
    let mut cleaning = Cleaning::with_uv_and_apt();
    cleaning.workshop.sandbox = Some(cleaning.workshop.home.dirs.home.clone());
    let applied = cleaning.workshop.apply_everything();
    assert_eq!(applied.report.skipped, 2);
    let reason = applied.explain_skip("owner:uv-cache-clean");
    assert!(reason.contains("DEEPWASH_SANDBOX"), "{reason}");
    assert_eq!(cleaning.system.read("order"), "");
}

#[test]
fn a_sandbox_refuses_every_command_outside_it() {
    let mut cleaning = Cleaning::with_uv_and_apt();
    cleaning.workshop.sandbox = Some(cleaning.workshop.home.create_folder("sandbox"));
    let applied = cleaning.workshop.apply_everything();
    assert_eq!(applied.report.skipped, 2);
    let reason = applied.explain_skip("owner:uv-cache-clean");
    assert!(reason.contains("DEEPWASH_SANDBOX"), "{reason}");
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
fn a_removal_that_takes_an_excluded_application_is_refused_by_apply_too() {
    let describe = |id: &str, packages: &[&str]| {
        let target = Target::Owner {
            command: OwnerCommand::AptRemove,
            command_line: Vec::new(),
            passed_on: Vec::new(),
            extra: packages.iter().map(ToString::to_string).collect(),
            place: None,
            also_changes: Vec::new(),
            shown: Some("made up".into()),
        };
        Item {
            id: id.into(),
            tool: Tool::Uninstall,
            ..describe_command(target)
        }
    };
    let mail = describe("mail", &["mail:native"]);
    let server = describe("server", &["server:native", "mail:amd64"]);
    let other = describe("other", &["other:native", "mail-data"]);
    let plan = Plan {
        items: vec![mail.clone()],
        ..Plan::default()
    };
    let mut selection = Selection::default();
    let excluded = ["mail".to_string()];
    selection.apply_flags(&plan, &[], &excluded).unwrap();
    let mounts = create_mount_table(&[]);
    let sorted = refuse_what_is_excluded(vec![&server, &other], &selection, &mounts);
    assert_eq!(sorted.accepted, [&other]);
    assert_eq!(sorted.refused[0].0, "server");
    assert!(sorted.refused[0].1.contains("'mail', which is excluded"));
}
