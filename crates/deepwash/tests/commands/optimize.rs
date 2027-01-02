use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::answering::answer;
use crate::guarded_script::{GuardedScript, Settings};
use crate::made_up_system::{MadeUpSystem, PASSWORD, QUESTION_OF_SUDO, write};
use crate::support::{Ran, is_there, report_not_run};

const UPDATE: &str = "echo \"$1\" >> \"$SYSTEM/updated.log\"; echo 2.4 > \"$1/version\"";
const ONE_FAILED: &str = "echo 'acme.service loaded failed failed Acme'";

fn run(system: &MadeUpSystem, arguments: &[&str]) -> Ran {
    let mut command = system.home.command();
    command
        .current_dir("/")
        .env("DEEPWASH_TEST_SYSTEM", &system.root)
        .args(arguments);
    let output = command.output().unwrap();
    Ran {
        code: output.status.code().unwrap(),
        results: String::from_utf8(output.stdout).unwrap(),
        messages: String::from_utf8(output.stderr).unwrap(),
    }
}

fn run_json(system: &MadeUpSystem, arguments: &[&str]) -> (i32, Value) {
    let ran = run(system, &[arguments, &["--json"]].concat());
    let document = serde_json::from_str(&ran.results);
    let document = document.unwrap_or_else(|error| panic!("{error}: {ran:?}"));
    (ran.code, document)
}

fn add_a_file_type(system: &MadeUpSystem) -> PathBuf {
    system.add_program("user-bin/update-mime-database", UPDATE);
    system.add_program("usr/bin/systemctl", ONE_FAILED);
    system.add_program("usr/bin/resolvectl", "echo ran > \"$SYSTEM/names.log\"");
    for folder in ["run/systemd/system", "run/systemd/resolve"] {
        fs::create_dir_all(system.root.join(folder)).unwrap();
    }
    let types = system.home.locate(&[".local", "share", "mime"]);
    fs::create_dir_all(types.join("packages")).unwrap();
    fs::write(types.join("packages").join("acme.xml"), "<mime-info/>").unwrap();
    types
}

fn find<'a>(document: &'a Value, list: &str, id: &str) -> &'a Value {
    let mut items = document[list].as_array().unwrap().iter();
    let item = items.find(|item| item["id"] == id);
    item.unwrap_or_else(|| panic!("no {id} in {document:#}"))
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn the_list_says_what_is_needed_and_does_nothing() {
    let system = MadeUpSystem::new();
    let types = add_a_file_type(&system);
    let ran = run(&system, &["optimize"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let command = format!(
        "Runs: {}/user-bin/update-mime-database '{}'",
        system.root.display(),
        types.display()
    );
    for text in [
        "[x] Renew the list of file types",
        "[ ] Forget stored addresses of web sites",
        &command,
        "1 service has failed: acme.service",
        "To see more, run: systemctl list-units --failed",
        "Selected: 1 task\nNot selected: 1 task\n",
        "Nothing was done. Use --apply to do the selected tasks.",
    ] {
        assert!(ran.results.contains(text), "{text}:\n{}", ran.results);
    }
    assert!(!ran.results.contains("removed"), "{}", ran.results);
    assert!(!system.has("updated.log") && !system.has("names.log"));
    assert!(!is_there(&system.home.locate_dirs().state));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_document_tells_tasks_from_reports() {
    let system = MadeUpSystem::new();
    let types = add_a_file_type(&system);
    let (code, document) = run_json(&system, &["optimize"]);
    assert_eq!(code, 0);
    let task = find(&document, "items", "file-types");
    assert_eq!(
        (&task["kind"], &task["need"]),
        (&json!("task"), &json!("needed"))
    );
    assert_eq!(task["path"], write(&types));
    assert_eq!(task["command"][1], write(&types));
    assert_eq!(
        (&task["ticked"], &task["shows_more"]),
        (&json!(true), &Value::Null)
    );
    assert!(task["changes"].is_string() && task["why"].is_string());
    let names = find(&document, "items", "dns-cache");
    assert_eq!(
        (&names["path"], &names["need"]),
        (&Value::Null, &json!("on_request"))
    );
    assert_eq!(names["command"][0], "sudo");
    let report = find(&document, "skipped", "failed-services");
    assert_eq!(
        (&report["kind"], &report["need"]),
        (&json!("report"), &json!("needed"))
    );
    assert_eq!(report["found"], "acme.service");
    assert_eq!(report["shows_more"], "systemctl list-units --failed");
    assert_eq!(report["command"], Value::Null);
    let (_, overview) = run_json(&system, &[]);
    let tools = overview["overview"]["tools"].as_array().unwrap();
    let tools: Vec<&Value> = tools.iter().map(|tool| &tool["tool"]).collect();
    assert_eq!(tools, ["clean", "docker", "purge"]);
    let (_, caches) = run_json(&system, &["clean"]);
    assert!(caches["items"][0].get("need").is_none(), "{caches:#}");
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
    assert!(system.has("updated.log") && !system.has("names.log"));
    let errors = document["errors"].to_string();
    assert!(errors.contains("resolvectl flush-caches"), "{errors}");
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
fn in_a_terminal_the_question_names_every_command_before_the_password() {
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
    let ran = answer(script, "", is_asked, &format!("y\n{PASSWORD}\n"));
    assert_eq!(ran.code, 0, "{}", ran.text);
    let (before, after) = ran.text.split_once("[y/N]").unwrap();
    for text in [
        "Runs: sudo /",
        "/user-bin/update-mime-database",
        "Do 2 tasks now?",
    ] {
        assert!(before.contains(text), "{text}: {before}");
    }
    assert!(!before.contains(QUESTION_OF_SUDO) && after.contains(QUESTION_OF_SUDO));
    assert!(system.has("names.log") && system.has("updated.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn what_is_needed_stands_first() {
    let system = MadeUpSystem::new();
    for program in ["update-mime-database", "update-desktop-database"] {
        system.add_program(&format!("user-bin/{program}"), UPDATE);
    }
    let share = system.home.locate(&[".local", "share"]);
    fs::create_dir_all(share.join("mime").join("packages")).unwrap();
    fs::create_dir_all(share.join("applications")).unwrap();
    let entry = "[Desktop Entry]\nType=Application\nName=Acme\nExec=acme\nMimeType=text/plain;\n";
    fs::write(share.join("applications").join("acme.desktop"), entry).unwrap();
    let results = run(&system, &["optimize"]).results;
    let find = |text: &str| results.find(text).unwrap_or_else(|| panic!("{results}"));
    assert!(
        find("[x] Renew the list of apps for file types")
            < find("[-] Renew the list of file types"),
        "{results}"
    );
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
