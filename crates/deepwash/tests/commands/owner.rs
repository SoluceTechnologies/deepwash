use serde_json::Value;

use crate::made_up_system::{MadeUpSystem, write};
use crate::support::{Ran, is_there};

pub const APT: &str = "owner:apt-clean";
pub const NIX: &str = "owner:nix-garbage";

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
        "sudo -H {root}/usr/bin/apt-get -o Dir::Cache::Archives={root}/var/cache/apt/archives clean",
        root = system.root.display()
    );
    let nix = format!(
        "{}/user-bin/nix-collect-garbage (with XDG_CONFIG_HOME from your environment)\n",
        system.root.display()
    );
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
    let names = serde_json::json!(["XDG_CONFIG_HOME"]);
    assert_eq!(nix["variables_from_environment"], names);
    assert_eq!(nix["path"], write(dead.parent().unwrap()));
    assert_eq!(nix["method"], Value::Null);
    assert_eq!(nix["rule"], "nix-garbage");
    assert_eq!(nix["name"], "Nix store");
    assert_eq!(nix["size"]["certainty"], "unknown");
    assert_eq!(nix["last_used"], Value::Null);
    let apt = find(&document, APT);
    assert_eq!(apt["command"][0], "sudo");
    assert_eq!(apt["command"][1], "-H");
    assert_eq!(apt["variables_from_environment"], serde_json::json!([]));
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
        "sudo: a password is required. To do it yourself, run: sudo -H {}/usr/bin/apt-get",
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
        item["command"][2],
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
fn a_cache_of_the_system_that_others_can_change_is_not_available_and_stays() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    let system = MadeUpSystem::new();
    let cache = system.root.join("var/cache/apt");
    set_permissions(&cache, Permissions::from_mode(0o775)).unwrap();
    let document = run_json(&system, &["clean"]).1;
    let skipped = &document["skipped"];
    let reason = format!(
        "another account than the one of the administrator can change '{}'",
        write(&cache)
    );
    assert_eq!(
        (skipped[0]["id"].as_str(), &skipped[1]),
        (Some(APT), &Value::Null)
    );
    let told = skipped[0]["reason"].as_str().unwrap();
    assert!(told.contains(&reason), "{told}");
    let ran = run(&system, &["clean", "--apply", "--select", APT]);
    assert_eq!(ran.code, 3, "{ran:?}");
    assert!(ran.results.contains(&reason), "{ran:?}");
    assert!(is_there(&system.package()));
    assert!(!system.has("sudo.log") && !system.has("apt.log"));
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
