use std::fs;

use super::fixtures::Workshop;

fn assert_git_cannot_say(workshop: &Workshop, relative: &str) {
    let found = workshop.scan();
    assert!(found.is_offered(workshop, relative));
    assert!(!found.is_ticked(workshop, relative), "{relative} is ticked");
    let reasons = found.list_reasons(workshop, relative);
    assert!(reasons[0].contains("Git could not say"), "{reasons:?}");
    let refusal = workshop.ask_guard(found.get(workshop, relative));
    assert!(refusal.unwrap_err().contains("Git could not say"));
}

#[test]
fn a_repository_that_describes_another_folder_gives_no_answer() {
    let workshop = Workshop::new();
    workshop.write("app/src/Cargo.toml");
    workshop.write("app/src/target/keep.txt");
    workshop.start_repository("app", "target\n");
    let source = workshop.path("app/src");
    let source = source.to_str().unwrap().replace('\\', "/");
    workshop.git("app", &["config", "core.worktree", &source]);
    workshop.git("app/src", &["add", "--force", "target/keep.txt"]);
    assert_git_cannot_say(&workshop, "app/src/target");
}

#[test]
fn a_repository_without_its_index_gives_no_answer() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/keep.txt");
    workshop.start_repository("app", "target\n");
    workshop.git("app", &["add", "--force", "target/keep.txt"]);
    workshop.git("app", &["commit", "-q", "-m", "first"]);
    fs::remove_file(workshop.path("app/.git/index")).unwrap();
    assert_git_cannot_say(&workshop, "app/target");
}

#[test]
fn a_damaged_index_gives_no_answer() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/keep.txt");
    workshop.start_repository("app", "target\n");
    workshop.git("app", &["add", "--force", "target/keep.txt"]);
    fs::write(workshop.path("app/.git/index"), "damaged").unwrap();
    assert_git_cannot_say(&workshop, "app/target");
}

#[test]
fn a_repository_just_created_gives_no_answer() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    workshop.write_text("app/.gitignore", "target\n");
    workshop.git("app", &["init", "-q", "--template="]);
    assert_git_cannot_say(&workshop, "app/target");
}

#[test]
fn a_bare_repository_gives_no_answer() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/dist/bundle.js");
    workshop.write("app/.next/page.html");
    workshop.start_repository("app", "dist\n.next\n");
    workshop.git("app", &["config", "core.bare", "true"]);
    assert_git_cannot_say(&workshop, "app/dist");
    assert_git_cannot_say(&workshop, "app/.next");
}

#[test]
fn a_linked_worktree_and_a_submodule_answer_with_their_own_index() {
    let workshop = Workshop::new();
    for place in ["library", "app"] {
        workshop.write(&format!("{place}/Cargo.toml"));
        workshop.start_repository(place, "target\n");
        workshop.git(place, &["add", "--all"]);
        workshop.git(place, &["commit", "-q", "-m", "first"]);
    }
    workshop.git("app", &["worktree", "add", "-q", "../worktree"]);
    let clone = ["-c", "protocol.file.allow=always", "submodule", "add", "-q"];
    workshop.git("app", &[&clone[..], &["../library", "library"]].concat());
    for place in ["worktree", "app/library"] {
        workshop.write(&format!("{place}/Cargo.toml"));
        workshop.write(&format!("{place}/target/output"));
    }
    let found = workshop.scan();
    assert!(found.is_ticked(&workshop, "worktree/target"));
    assert!(found.is_ticked(&workshop, "app/library/target"));
}

#[cfg(unix)]
#[test]
fn a_repository_whose_name_holds_a_line_end_answers() {
    let workshop = Workshop::new();
    workshop.write("odd\nname\n/Cargo.toml");
    workshop.write("odd\nname\n/target/output");
    workshop.start_repository("odd\nname\n", "target\n");
    let found = workshop.scan();
    assert!(found.is_ticked(&workshop, "odd\nname\n/target"));
}
