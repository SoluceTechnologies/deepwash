use serde_json::Value;

use crate::answering::{Answered, answer};
use crate::guarded_script::{GuardedScript, Settings};
use crate::made_up_system::{MadeUpSystem, PASSWORD, QUESTION_OF_SUDO, write};
use crate::support::{Ran, is_there, report_not_run};

const APT: &str = "owner:apt-clean";
const NIX: &str = "owner:nix-garbage";

fn run(system: &MadeUpSystem, arguments: &[&str]) -> Ran {
    let mut command = system.home.command();
    command
        .current_dir("/")
        .env_remove("DEEPWASH_SANDBOX")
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
    (
        ran.code,
        document.unwrap_or_else(|error| panic!("{error}: {ran:?}")),
    )
}

fn find<'a>(document: &'a Value, id: &str) -> &'a Value {
    let mut items = document["items"].as_array().unwrap().iter();
    items.find(|item| item["id"] == id).unwrap_or(&Value::Null)
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn the_list_shows_the_whole_command_and_starts_nothing() {
    let system = MadeUpSystem::new();
    system.add_nix();
    let ran = run(&system, &["clean"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let apt = format!(
        "sudo {root}/usr/bin/apt-get -o Dir::Cache::Archives={root}/var/cache/apt/archives clean",
        root = system.root.display()
    );
    let nix = format!("{}/user-bin/nix-collect-garbage\n", system.root.display());
    for text in [
        "apt packages (rule apt-clean)",
        &apt,
        &nix,
        APT,
        "not selected: it needs the rights of the administrator",
        "the line that starts with 'owner:' below a command",
    ] {
        assert!(ran.results.contains(text), "{text}:\n{}", ran.results);
    }
    assert!(!system.has("apt.log") && !system.has("nix.log"));
    assert!(!is_there(&system.home.locate_dirs().state));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_command_in_a_document_is_a_list_of_words() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let (code, document) = run_json(&system, &["clean"]);
    assert_eq!(code, 0);
    let nix = find(&document, NIX);
    let program = format!("{}/user-bin/nix-collect-garbage", system.root.display());
    assert_eq!(nix["command"], serde_json::json!([program]));
    assert_eq!(nix["path"], write(dead.parent().unwrap()));
    assert_eq!(nix["method"], Value::Null);
    assert_eq!(nix["rule"], "nix-garbage");
    assert_eq!(nix["name"], "Nix store");
    assert_eq!(nix["size"]["certainty"], "unknown");
    assert_eq!(nix["last_used"], Value::Null);
    let apt = find(&document, APT);
    assert_eq!(apt["command"][0], "sudo");
    assert_eq!(apt["ticked"], false);
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn without_a_terminal_a_refused_sudo_skips_its_item_and_the_rest_goes_on() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let both = ["clean", "--apply", "--select", APT, "--select", NIX];
    let ran = run(&system, &both);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(!is_there(&dead) && is_there(&system.package()));
    let by_hand = format!(
        "sudo: a password is required. To do it yourself, run: sudo {}/usr/bin/apt-get",
        system.root.display()
    );
    assert!(ran.results.contains(&by_hand), "{}", ran.results);
    assert!(!ran.messages.contains("password now"), "{ran:?}");
    let (code, document) = run_json(&system, &["clean", "--apply", "--select", APT]);
    assert_eq!(code, 3, "{document}");
    assert_eq!(document["errors"][0]["id"], APT);
    let history = run_json(&system, &["history"]).1;
    let item = find(&history["runs"][1], APT);
    assert_eq!(
        item["command"][1],
        format!("{}/usr/bin/apt-get", system.root.display())
    );
    assert_eq!((&item["path"], &item["kind"]), (&Value::Null, &Value::Null));
    assert_eq!(item["rule"], "apt-clean");
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn an_excluded_folder_keeps_its_command() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    for (option, name) in [
        ("--exclude", write(dead.parent().unwrap())),
        ("--exclude", NIX),
    ] {
        let arguments = ["clean", "--apply", "--select", NIX, option, name];
        let ran = run(&system, &arguments);
        assert!(is_there(&dead) && !system.has("nix.log"), "{ran:?}");
    }
    let kept = format!("keep = ['{}']", write(dead.parent().unwrap()));
    system.home.write_config(&kept);
    let ran = run(&system, &["clean", "--apply", "--select", NIX]);
    assert_eq!(ran.code, 3, "{ran:?}");
    assert!(ran.results.contains("in your keep list"), "{ran:?}");
    assert!(is_there(&dead) && !system.has("nix.log"));
}

#[test]
fn the_sandbox_lists_no_command() {
    let system = MadeUpSystem::new();
    system.add_nix();
    let (code, document) = system.home.run_json(&["clean"]);
    assert_eq!(code, 0);
    assert_eq!(document["items"], serde_json::json!([]));
}

fn run_in_a_terminal(system: &MadeUpSystem, password: &str) -> Option<Answered> {
    let settings = Settings {
        variables: &[("DEEPWASH_TEST_SYSTEM", system.write_root())],
        is_in_sandbox: false,
        ..Settings::default()
    };
    let command = format!("cd /; \"$DEEPWASH\" clean --apply --select {APT} --select {NIX}");
    let Some(script) = GuardedScript::start(&system.home, &command, &settings) else {
        report_not_run("the program 'script' is not installed");
        return None;
    };
    let is_asked = |text: &[u8]| text.ends_with(b"[y/N] ");
    let typed = format!("y\n{password}");
    Some(answer(script, "", is_asked, &typed))
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn sudo_asks_once_after_the_answer_and_the_command_runs() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(ran) = run_in_a_terminal(&system, &format!("{PASSWORD}\n")) else {
        return;
    };
    assert_eq!(ran.code, 0, "{}", ran.text);
    assert!(!is_there(&system.package()) && !is_there(&dead));
    assert_eq!(
        ran.text.matches(QUESTION_OF_SUDO).count(),
        1,
        "{}",
        ran.text
    );
    let (before, after) = ran.text.split_once("[y/N]").unwrap();
    assert!(!before.contains(QUESTION_OF_SUDO) && after.contains(QUESTION_OF_SUDO));
    for text in ["Runs: sudo /", "after sudo asks for your password: 1"] {
        assert!(before.contains(text), "{text}: {before}");
    }
    let expected = format!("-n -- {}/usr/bin/apt-get -o", system.root.display());
    assert!(system.read("sudo.log").starts_with(&expected));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_wrong_password_skips_what_needs_it_and_the_rest_goes_on() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(ran) = run_in_a_terminal(&system, "wrong\n") else {
        return;
    };
    assert_eq!(ran.code, 0, "{}", ran.text);
    assert!(is_there(&system.package()) && !is_there(&dead));
    let reason = "sudo gave no right of the administrator. To do it yourself, run: sudo /";
    assert!(ran.text.contains(reason), "{}", ran.text);
    assert!(!system.has("sudo.log") && !system.has("apt.log"));
}
