use std::env;
use std::ffi::OsStr;
use std::fs;
use std::process::Command;

use super::fixtures::Workshop;

const NAME_OF_TEST_WITHOUT_GIT: &str =
    "providers::projects::tests::without_git::without_git_program_items_needing_it_are_unticked";
const WITHOUT_GIT: &str = "DEEPWASH_TEST_WITHOUT_GIT";

#[test]
fn a_broken_repository_leaves_its_items_unticked_with_the_reason() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    workshop.write_text("app/.git", "gitdir: /nowhere/at/all\n");
    let found = workshop.scan();
    assert!(found.is_offered(&workshop, "app/target"));
    assert!(!found.is_ticked(&workshop, "app/target"));
    let reasons = found.list_reasons(&workshop, "app/target");
    assert!(reasons[0].contains("Git could not say"), "{reasons:?}");
    let refusal = workshop.ask_guard(found.get(&workshop, "app/target"));
    assert!(refusal.unwrap_err().contains("Git could not say"));
}

#[test]
fn without_git_program_items_needing_it_are_unticked() {
    if env::var_os(WITHOUT_GIT).is_none() {
        let output = Command::new(env::current_exe().unwrap())
            .args(["--exact", NAME_OF_TEST_WITHOUT_GIT, "--nocapture"])
            .env(WITHOUT_GIT, "1")
            .env("PATH", "")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        return;
    }
    let workshop = Workshop::new();
    for project in ["inside", "outside"] {
        workshop.write(&format!("{project}/Cargo.toml"));
        workshop.write(&format!("{project}/target/output"));
    }
    workshop.write("inside/dist/bundle.js");
    fs::create_dir(workshop.path("inside/.git")).unwrap();
    let found = workshop.scan();
    for place in ["inside/target", "inside/dist"] {
        assert!(found.is_offered(&workshop, place));
        assert!(!found.is_ticked(&workshop, place));
        let reasons = found.list_reasons(&workshop, place);
        assert!(reasons[0].contains("git was not found"), "{reasons:?}");
        let refusal = workshop.ask_guard(found.get(&workshop, place)).unwrap_err();
        assert!(refusal.contains("git was not found"), "{refusal}");
    }
    assert!(found.is_ticked(&workshop, "outside/target"));
    assert_eq!(env::var_os("PATH").as_deref(), Some(OsStr::new("")));
}
