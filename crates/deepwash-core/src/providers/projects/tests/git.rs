use super::fixtures::Workshop;
use crate::exec::{ProbeError, Program};
use crate::model::State;
use crate::providers::projects::git::read_ignored;

#[test]
fn tracked_dist_is_never_offered() {
    let workshop = Workshop::new();
    workshop.write("library/package.json");
    workshop.write("library/dist/index.js");
    workshop.start_repository("library", "dist/\n");
    workshop.git("library", &["add", "--force", "dist/index.js"]);
    let found = workshop.scan();
    let reason = found.explain_skip(&workshop, "library/dist");
    assert!(reason.contains("tracked by Git"), "{reason}");
}

#[test]
fn tracked_src_build_is_never_offered() {
    let workshop = Workshop::new();
    workshop.write("library/package.json");
    workshop.write("library/src/build/config.js");
    workshop.write("library/packages/tools/package.json");
    workshop.write("library/packages/tools/build/config.js");
    workshop.start_repository("library", "");
    workshop.git("library", &["add", "--all"]);
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    found.explain_skip(&workshop, "library/packages/tools/build");
}

#[test]
fn a_tracked_file_deep_inside_any_row_refuses_it() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/debug/build/deep/notes.txt");
    workshop.write("web/package.json");
    workshop.write("web/package-lock.json");
    workshop.write("web/node_modules/.package-lock.json");
    workshop.write("web/node_modules/patched/index.js");
    for (project, file) in [
        ("app", "target/debug/build/deep/notes.txt"),
        ("web", "node_modules/patched/index.js"),
    ] {
        workshop.start_repository(project, "target\nnode_modules\n");
        workshop.git(project, &["add", "--force", file]);
    }
    let found = workshop.scan();
    found.explain_skip(&workshop, "app/target");
    found.explain_skip(&workshop, "web/node_modules");
}

#[test]
fn another_letter_case_or_accent_form_in_the_index_still_refuses() {
    let workshop = Workshop::new();
    workshop.write("composed/caf\u{e9}/Cargo.toml");
    workshop.write("composed/caf\u{e9}/target/kept");
    workshop.write("composed/App/Cargo.toml");
    workshop.write("composed/App/target/kept");
    workshop.start_repository("composed", "");
    let empty_blob = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
    for name in ["cafe\u{301}/target/kept", "app/Target/kept"] {
        let entry = format!("100644,{empty_blob},{name}");
        workshop.git(
            "composed",
            &[
                "-c",
                "core.ignoreCase=false",
                "-c",
                "core.precomposeUnicode=false",
                "update-index",
                "--add",
                "--cacheinfo",
                &entry,
            ],
        );
    }
    let found = workshop.scan();
    found.explain_skip(&workshop, "composed/caf\u{e9}/target");
    found.explain_skip(&workshop, "composed/App/target");
}

#[test]
fn untracked_dist_that_git_does_not_ignore_is_not_offered() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/dist/new-work.js");
    workshop.write("app/coverage/report.html");
    workshop.start_repository("app", "coverage/\n");
    let found = workshop.scan();
    let reason = found.explain_skip(&workshop, "app/dist");
    assert!(reason.contains("does not ignore"), "{reason}");
    assert!(found.is_ticked(&workshop, "app/coverage"));
}

#[test]
fn dist_outside_git_is_listed_unticked() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/dist/bundle.js");
    let found = workshop.scan();
    assert!(found.is_offered(&workshop, "app/dist"));
    assert!(!found.is_ticked(&workshop, "app/dist"));
    let reasons = found.list_reasons(&workshop, "app/dist");
    assert!(
        reasons[0].contains("not in a Git repository"),
        "{reasons:?}"
    );
    workshop
        .ask_guard(found.get(&workshop, "app/dist"))
        .unwrap();
}

#[test]
fn extra_name_still_obeys_git_guard() {
    let mut workshop = Workshop::new();
    workshop.extra_names = vec!["generated".into(), ".git".into(), "src".into()];
    for project in ["tracked", "visible", "ignored", "outside"] {
        workshop.write(&format!("{project}/go.mod"));
        workshop.write(&format!("{project}/generated/code.go"));
    }
    workshop.write("nothing-beside/generated/code.go");
    workshop.write("ignored/src/main.go");
    workshop.start_repository("tracked", "generated\n");
    workshop.git("tracked", &["add", "--force", "generated/code.go"]);
    workshop.start_repository("visible", "");
    workshop.start_repository("ignored", "generated\n");
    let found = workshop.scan();
    found.explain_skip(&workshop, "tracked/generated");
    found.explain_skip(&workshop, "visible/generated");
    found.explain_skip(&workshop, "ignored/src");
    assert!(found.is_ticked(&workshop, "ignored/generated"));
    assert!(found.is_offered(&workshop, "outside/generated"));
    assert!(!found.is_ticked(&workshop, "outside/generated"));
    assert_eq!(found.items.len(), 5, "{:#?}", found.list_ids());
}

#[test]
fn a_candidate_that_is_a_repository_or_a_worktree_is_never_offered() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/notes.txt");
    workshop.start_repository("app/target", "");
    workshop.write("web/package.json");
    workshop.write("web/.next/page.html");
    workshop.write_text("web/.next/.git", "gitdir: /nowhere\n");
    let found = workshop.scan();
    for place in ["app/target", "web/.next"] {
        let reason = found.explain_skip(&workshop, place);
        assert!(reason.contains("Git repository of its own"), "{reason}");
    }
}

#[test]
fn the_innermost_repository_decides() {
    let workshop = Workshop::new();
    workshop.write("outer/package.json");
    workshop.write("outer/inner/package.json");
    workshop.write("outer/inner/dist/bundle.js");
    workshop.start_repository("outer", "dist\n");
    workshop.start_repository("outer/inner", "");
    workshop.write("outer/linked/README.md");
    workshop.git("outer", &["add", ".gitignore", "package.json"]);
    workshop.git("outer", &["commit", "-q", "-m", "first"]);
    workshop.git("outer", &["worktree", "add", "-q", "../worktree"]);
    workshop.write("worktree/dist/bundle.js");
    let found = workshop.scan();
    found.explain_skip(&workshop, "outer/inner/dist");
    assert!(found.is_ticked(&workshop, "worktree/dist"));
}

#[test]
fn a_scanned_folder_inside_a_repository_asks_that_repository() {
    let workshop = Workshop::new();
    workshop.write("mono/packages/app/package.json");
    workshop.write("mono/packages/app/dist/bundle.js");
    workshop.write("mono/packages/app/coverage/kept.txt");
    workshop.start_repository("mono", "dist\n");
    workshop.git("mono", &["add", "packages/app/coverage"]);
    let found = workshop.scan_roots(&[workshop.path("mono/packages")]);
    assert!(found.is_ticked(&workshop, "mono/packages/app/dist"));
    found.explain_skip(&workshop, "mono/packages/app/coverage");
}

#[test]
fn two_hundred_candidates_of_one_repository_are_judged_together() {
    let workshop = Workshop::new();
    for index in 0..100 {
        workshop.write(&format!("mono/package-{index}/package.json"));
        workshop.write(&format!("mono/package-{index}/dist/bundle.js"));
        workshop.write(&format!("mono/package-{index}/.next/page.html"));
    }
    workshop.start_repository("mono", "dist\n.next\n");
    workshop.git(
        "mono",
        &["add", "--force", "package-7/dist", "package-8/.next"],
    );
    let found = workshop.scan();
    let count =
        |state: fn(&State) -> bool| found.items.iter().filter(|item| state(&item.state)).count();
    assert_eq!(found.items.len(), 200);
    assert_eq!(count(|state| matches!(state, State::Available)), 198);
    found.explain_skip(&workshop, "mono/package-7/dist");
    found.explain_skip(&workshop, "mono/package-8/.next");
}

#[test]
fn only_a_silent_code_1_means_that_nothing_is_ignored() {
    let fail = |code, message: &str| {
        read_ignored(Err(ProbeError::Failed {
            program: Program::Git,
            code,
            message: message.to_string(),
        }))
    };
    assert!(fail(Some(1), "").unwrap().is_empty());
    for (code, message) in [(Some(1), "stopped"), (Some(128), ""), (None, "")] {
        assert!(fail(code, message).is_err(), "{code:?} {message}");
    }
    let ignored = read_ignored(Ok(b"./dist\0./a\nb/dist\0".to_vec())).unwrap();
    assert_eq!(ignored.len(), 2);
    assert!(ignored.contains(b"a\nb/dist".as_slice()));
}
