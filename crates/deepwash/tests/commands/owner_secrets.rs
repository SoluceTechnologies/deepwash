use std::fs;
use std::path::Path;

use crate::answering::answer;
use crate::guarded_script::{GuardedScript, Settings};
use crate::made_up_system::MadeUpSystem;
use crate::owner::NIX;
use crate::support::report_not_run;

pub const TOKEN: &str = "made-up-token-7f3a";
pub const SETTINGS: &str = "access-tokens = example.org=made-up-token-7f3a";
pub const NAMES_THE_VARIABLE: &str = "NIX_CONFIG";
const REPEATS_ITS_SETTINGS: &str = "[ -n \"$NIX_CONFIG\" ] && : > \"$SYSTEM/was-given\"
echo \"syntax error in configuration line '$NIX_CONFIG'\" >&2
echo \"$NIX_CONFIG\"";

pub fn add_nix_that_repeats_its_settings(system: &MadeUpSystem, code: i32) {
    system.add_nix();
    let script = format!("{REPEATS_ITS_SETTINGS}\nexit {code}");
    system.add_program("user-bin/nix-collect-garbage", &script);
}

fn run(system: &MadeUpSystem, arguments: &[&str]) -> String {
    let mut command = system.home.command();
    command
        .current_dir("/")
        .env_remove("DEEPWASH_SANDBOX")
        .env("DEEPWASH_TEST_SYSTEM", &system.root)
        .env(NAMES_THE_VARIABLE, SETTINGS)
        .args(arguments);
    let output = command.output().unwrap();
    let texts = [output.stdout, output.stderr];
    texts.map(|text| String::from_utf8(text).unwrap()).concat()
}

pub fn find_the_token_in_files(folder: &Path, left_out: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path == left_out {
            continue;
        }
        if path.is_dir() {
            found.extend(find_the_token_in_files(&path, left_out));
        } else if String::from_utf8_lossy(&fs::read(&path).unwrap()).contains(TOKEN) {
            found.push(path.display().to_string());
        }
    }
    found
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_secret_in_the_settings_of_nix_is_neither_shown_nor_written() {
    for code in [0, 1] {
        let system = MadeUpSystem::new();
        add_nix_that_repeats_its_settings(&system, code);
        let apply = ["clean", "--apply", "--yes", "--debug", "--select", NIX];
        for arguments in [
            &["clean", "--debug"][..],
            &["clean", "--json"],
            &apply,
            &[&apply[..], &["--json"]].concat(),
            &["history"],
            &["history", "--json"],
        ] {
            let text = run(&system, arguments);
            assert!(!text.contains(TOKEN), "{arguments:?}: {text}");
            assert!(text.contains(NAMES_THE_VARIABLE), "{arguments:?}: {text}");
        }
        assert!(system.has("was-given"));
        let found = find_the_token_in_files(&system.home.sandbox, &system.root);
        assert!(found.is_empty(), "{found:?}");
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_secret_in_the_settings_of_nix_is_not_in_the_question() {
    let system = MadeUpSystem::new();
    add_nix_that_repeats_its_settings(&system, 1);
    let settings = Settings {
        variables: &[
            ("DEEPWASH_TEST_SYSTEM", system.write_root()),
            (NAMES_THE_VARIABLE, SETTINGS),
        ],
        is_in_sandbox: false,
        ..Settings::default()
    };
    let command = format!("cd /; \"$DEEPWASH\" clean --apply --select {NIX}");
    let Some(script) = GuardedScript::start(&system.home, &command, &settings) else {
        return report_not_run("the program 'script' is not installed");
    };
    let is_asked = |text: &[u8]| text.ends_with(b"[y/N] ");
    let ran = answer(script, "", is_asked, "y\n");
    assert!(system.has("was-given"), "{}", ran.text);
    assert!(ran.text.contains("Runs: "), "{}", ran.text);
    assert!(!ran.text.contains(TOKEN), "{}", ran.text);
}
