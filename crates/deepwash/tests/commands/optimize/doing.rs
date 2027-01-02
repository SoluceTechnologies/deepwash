use std::fs;

use serde_json::json;

use super::add_a_file_type;
use crate::answering::answer;
use crate::guarded_script::{GuardedScript, Settings};
use crate::made_up_system::{MadeUpSystem, write};
use crate::owner::{run, run_json};
use crate::support::report_not_run;

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_named_task_that_is_done_already_is_no_refusal() {
    let system = MadeUpSystem::new();
    add_a_file_type(&system);
    let arguments = ["optimize", "--apply", "--select", "file-types"];
    assert_eq!(run(&system, &arguments).code, 0);
    let again = run(&system, &arguments);
    assert_eq!(again.code, 0, "{again:?}");
    let expected = "'file-types': nothing to do. No file type was added";
    assert!(again.messages.contains(expected), "{again:?}");
    let (code, document) = run_json(&system, &arguments);
    assert_eq!((code, &document["errors"]), (0, &json!([])));
    assert_eq!(system.read("updated.log").lines().count(), 1);
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn what_goes_wrong_is_never_told_in_words_of_a_removal() {
    let system = MadeUpSystem::new();
    add_a_file_type(&system);
    let wrong = run(&system, &["optimize", "--select", "no-such-task"]);
    assert!(wrong.messages.ends_with("Nothing was done.\n"), "{wrong:?}");
    system.home.write_config("keeep = []");
    let broken = run(&system, &["optimize", "--apply"]);
    let text = format!("{}{}", broken.messages, broken.results);
    assert!(text.contains("Nothing was done"), "{text}");
    assert!(!text.contains("emoved"), "{text}");
    let help = run(&system, &["optimize", "--help"]).results;
    for text in [
        "do the selected tasks",
        "Do not ask before removing or doing",
    ] {
        let words: Vec<&str> = help.split_whitespace().collect();
        assert!(words.join(" ").contains(text), "{help}");
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_handmade_file_keeps_the_task_away_and_the_command_is_still_shown() {
    let system = MadeUpSystem::new();
    let types = add_a_file_type(&system);
    fs::create_dir_all(types.join("image")).unwrap();
    fs::write(types.join("image").join("x-mine.xml"), "mine").unwrap();
    let ran = run(&system, &["optimize", "--apply", "--select", "file-types"]);
    assert_eq!(ran.code, 3, "{ran:?}");
    assert!(ran.results.contains("[-] Renew the list of file types"));
    for text in [
        "image/x-mine.xml' was not made by update-mime-database",
        "Runs: ",
    ] {
        assert!(ran.results.contains(text), "{}", ran.results);
    }
    assert!(!system.has("updated.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn apply_does_what_is_needed_once() {
    let system = MadeUpSystem::new();
    let types = add_a_file_type(&system);
    let ran = run(&system, &["optimize", "--apply"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(
        ran.results
            .contains("done     Renew the list of file types")
    );
    assert!(ran.results.contains("Done: 1 task. Skipped: 0. Failed: 0."));
    assert!(!ran.results.contains("emoved"), "{}", ran.results);
    assert_eq!(system.read("updated.log"), format!("{}\n", types.display()));
    assert!(!system.has("names.log"));
    let again = run(&system, &["optimize", "--apply"]);
    assert_eq!(again.code, 0);
    assert!(again.results.contains("no task is selected"), "{again:?}");
    assert_eq!(system.read("updated.log").lines().count(), 1);
    let history = run(&system, &["history"]).results;
    assert!(history.contains("optimize: did 1 task"), "{history}");
    assert!(history.contains("done     Renew the list"), "{history}");
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn what_is_chosen_by_name_is_done_or_left() {
    let system = MadeUpSystem::new();
    add_a_file_type(&system);
    let ran = run(&system, &["optimize", "--apply", "--exclude", "file-types"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(!system.has("updated.log"));
    let (code, document) = run_json(&system, &["optimize", "--apply", "--select", "dns-cache"]);
    assert_eq!(code, 0, "{document:#}");
    assert!(system.has("updated.log") && system.has("names.log"));
    assert_eq!(document["errors"], json!([]));
    for (arguments, expected, text) in [
        (
            &["optimize", "--select", "failed-services"][..],
            3,
            "1 service has failed",
        ),
        (&["optimize", "--select", "no-such-task"], 2, "no-such-task"),
        (&["optimize", "--min-size", "1G"], 2, "--min-size"),
    ] {
        let ran = run(&system, arguments);
        assert_eq!(ran.code, expected, "{ran:?}");
        assert!(ran.messages.contains(text), "{ran:?}");
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_kept_folder_is_left_alone() {
    let system = MadeUpSystem::new();
    let types = add_a_file_type(&system);
    system
        .home
        .write_config(&format!("keep = ['{}']", write(&types)));
    let ran = run(&system, &["optimize", "--apply"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(ran.results.contains("in your keep list"), "{ran:?}");
    assert!(!system.has("updated.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn in_a_terminal_the_question_names_every_command() {
    let system = MadeUpSystem::new();
    add_a_file_type(&system);
    let settings = Settings {
        variables: &[("DEEPWASH_TEST_SYSTEM", system.write_root())],
        ..Settings::default()
    };
    let command = "cd /; \"$DEEPWASH\" optimize --apply --select dns-cache";
    let Some(script) = GuardedScript::start(&system.home, command, &settings) else {
        return report_not_run("the program 'script' is not installed");
    };
    let is_asked = |text: &[u8]| text.ends_with(b"[y/N] ");
    let ran = answer(script, "", is_asked, "y\n");
    assert_eq!(ran.code, 0, "{}", ran.text);
    let (before, _) = ran.text.split_once("[y/N]").unwrap();
    for text in [
        "/user-bin/resolvectl flush-caches",
        "/user-bin/update-mime-database",
        "Do 2 tasks now?",
    ] {
        assert!(before.contains(text), "{text}: {before}");
    }
    assert!(system.has("names.log") && system.has("updated.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn the_sandbox_refuses_a_program_outside_of_it() {
    let system = MadeUpSystem::new();
    let types = add_a_file_type(&system);
    let outside = MadeUpSystem::new();
    let program = system.root.join("user-bin/update-mime-database");
    let elsewhere = outside.root.join("user-bin/update-mime-database");
    fs::copy(&program, &elsewhere).unwrap();
    let mut command = system.home.command();
    command
        .current_dir("/")
        .env("DEEPWASH_TEST_SYSTEM", &outside.root)
        .args(["optimize", "--apply"]);
    let output = command.output().unwrap();
    let results = String::from_utf8(output.stdout).unwrap();
    assert!(results.contains("DEEPWASH_SANDBOX"), "{results}");
    assert!(!system.has("updated.log") && !types.join("version").exists());
}
