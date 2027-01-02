use assert_cmd::Command;
use deepwash_fake_engine::{FakeEngine, Stock};
use serde_json::Value;

use crate::support::{MadeUpHome, Ran, is_there};

fn start(home: &MadeUpHome, engine: &str, arguments: &[&str]) -> Command {
    let mut command = home.command_for_an_engine();
    command.env("DOCKER_HOST", engine).args(arguments);
    command
}

fn run(home: &MadeUpHome, engine: &str, arguments: &[&str]) -> Ran {
    let output = start(home, engine, arguments).output().unwrap();
    Ran {
        code: output.status.code().unwrap(),
        results: String::from_utf8(output.stdout).unwrap(),
        messages: String::from_utf8(output.stderr).unwrap(),
    }
}

fn run_json(home: &MadeUpHome, engine: &str, arguments: &[&str]) -> Value {
    let ran = run(home, engine, arguments);
    assert_eq!(ran.code, 0, "{ran:?}");
    serde_json::from_str(&ran.results).unwrap()
}

fn assert_no_trace(home: &MadeUpHome) {
    let dirs = home.locate_dirs();
    assert!(!is_there(&dirs.state) && !is_there(&dirs.cache));
}

#[test]
fn no_arguments_without_terminal_prints_text_summary() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let old = home.create_project("app");
    let recent = home.create_project_of("fresh", 0, 100);
    for arguments in [&[][..], &["--no-tui"], &["--no-color"]] {
        let ran = run(&home, &engine.host, arguments);
        assert_eq!(ran.code, 0, "{ran:?}");
        for expected in [
            "Clean  caches of your applications and developer tools\n",
            "Docker  containers, images and caches\n",
            "Purge  build output of your projects\n",
            "Free space on the disk of your home folder: ",
            "Nothing was removed. ",
            "The selected items are what --apply would remove",
            "'deepwash clean'",
            "'deepwash docker'",
            "'deepwash purge'",
        ] {
            assert!(ran.results.contains(expected), "{}", ran.results);
        }
        assert_eq!(ran.messages, "");
    }
    assert!(is_there(&old) && is_there(&recent));
    assert_eq!(engine.list_changes(), [""; 0]);
    assert_no_trace(&home);
}

#[test]
fn the_summary_holds_the_numbers_of_the_commands() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    home.create_project_of("fresh", 0, 100);
    home.create_cache();
    home.create_costly_cache();
    let summary = run_json(&home, &engine.host, &["--json"]);
    assert_eq!(summary["schema_version"], 1);
    assert_eq!(summary["command"], Value::Null);
    assert_eq!(summary["dry_run"], true);
    assert_eq!(summary["incomplete"], false);
    let free_space = summary["overview"]["free_space"].as_u64().unwrap();
    assert!(free_space > 0);
    assert!(summary["overview"]["total_space"].as_u64().unwrap() > free_space);
    let tools = summary["overview"]["tools"].as_array().unwrap();
    let mut ticked = 0;
    for (tool, name) in tools.iter().zip(["clean", "docker", "purge", "installer"]) {
        let list = run_json(&home, &engine.host, &[name, "--json"]);
        let totals = &list["totals"];
        assert_eq!(tool["tool"], name);
        assert_eq!(tool["problem"], Value::Null);
        assert_eq!(tool["could_be_freed"]["items"], totals["items"]);
        assert_eq!(tool["not_available"], totals["skipped"]);
        assert_eq!(tool["ticked"]["items"], totals["ticked"]);
        assert_eq!(tool["ticked"]["size"], totals["ticked_size"]);
        ticked += totals["ticked"].as_u64().unwrap();
    }
    assert_eq!(tools.len(), 4);
    assert_eq!(summary["totals"]["ticked"], ticked);
    assert_eq!(summary["engines"][0]["name"], "default");
}

#[test]
fn docker_down_does_not_hide_purge() {
    let home = MadeUpHome::new();
    home.create_project("app");
    let mut stopped = FakeEngine::start("1.57");
    stopped.stop();
    for engine in ["", &stopped.host] {
        let ran = run(&home, engine, &[]);
        assert_eq!(ran.code, 0, "{ran:?}");
        assert!(ran.results.contains("Docker: not running\n"), "{ran:?}");
        assert!(ran.results.contains("Deepwash never starts an engine"));
        let (_, purge) = ran.results.split_once("Purge  ").unwrap();
        assert!(purge.contains("1 item"), "{purge}");
        let document = run_json(&home, engine, &["--json"]);
        let tools = &document["overview"]["tools"];
        let problem = tools[1]["problem"].as_str().unwrap();
        assert!(problem.contains("Deepwash never starts an engine"));
        assert_eq!(tools[1]["could_be_freed"], Value::Null);
        assert_eq!(tools[2]["ticked"]["items"], 1);
    }
}

#[test]
fn an_engine_of_another_computer_is_not_contacted() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve_on_the_network());
    let ran = run(&home, &engine.host, &[]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(ran.results.contains("Docker: on another computer\n"));
    assert!(ran.results.contains("--host tcp://"), "{ran:?}");
    let total = "Total: not known (Docker: on another computer)\n";
    assert!(ran.results.contains(total), "{ran:?}");
    assert_eq!(engine.list_requests(), [""; 0]);
}

#[test]
fn nothing_can_be_summarised_without_a_home() {
    let home = MadeUpHome::new();
    let nowhere = home.locate(&["missing"]);
    let mut command = start(&home, "", &["--json"]);
    command.env("HOME", &nowhere).env("USERPROFILE", &nowhere);
    assert_eq!(command.output().unwrap().status.code(), Some(2));
}

#[test]
fn an_option_that_removes_needs_a_command() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    for option in ["--apply", "--yes", "--no-journal", "--dry-run"] {
        let ran = home.run(&[option]);
        assert_eq!(ran.code, 2, "{ran:?}");
        assert!(ran.messages.contains("deepwash purge"), "{ran:?}");
    }
    assert!(is_there(&target));
    assert_no_trace(&home);
}

#[cfg(unix)]
mod interrupted {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};
    use std::time::Duration;

    use deepwash_fake_engine::{Reply, Stock};
    use serde_json::Value;

    use crate::support::MadeUpHome;

    const MUCH_LONGER_THAN_THE_TEST: Duration = Duration::from_secs(20);

    #[allow(
        clippy::disallowed_methods,
        reason = "the test starts the program and sends a signal to it"
    )]
    #[test]
    fn a_slow_engine_is_named_and_ctrl_c_ends_the_summary() {
        let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
        let too_late = Reply::Late(MUCH_LONGER_THAN_THE_TEST, Box::new(Reply::HangsUp));
        engine.reply("/system/df", too_late);
        let mut program = home
            .isolate(Command::new(env!("CARGO_BIN_EXE_deepwash")))
            .arg("--json")
            .env("DOCKER_HOST", &engine.host)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let messages = BufReader::new(program.stderr.take().unwrap());
        let mut lines = messages.lines().map(Result::unwrap);
        assert!(lines.any(|line| line.contains("Waiting for the Docker engine")));
        let signal = Command::new("kill")
            .args(["-INT", &program.id().to_string()])
            .status();
        assert!(signal.unwrap().success());
        let mut results = String::new();
        let mut output = program.stdout.take().unwrap();
        output.read_to_string(&mut results).unwrap();
        assert_eq!(program.wait().unwrap().code(), Some(130));
        let document: Value = serde_json::from_str(&results).unwrap();
        assert_eq!(document["cancelled"], true);
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_makes_the_total_a_lower_bound() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    let closed = home.locate(&["Projects", "closed"]);
    std::fs::create_dir(&closed).unwrap();
    set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let is_closed = std::fs::read_dir(&closed).is_err();
    let ran = run(&home, "", &[]);
    let document = run_json(&home, &engine.host, &["--json"]);
    set_permissions(&closed, Permissions::from_mode(0o755)).unwrap();
    if !is_closed {
        return crate::support::report_not_run("this account can read every folder");
    }
    assert!(
        ran.results.contains("1 folder could not be read"),
        "{ran:?}"
    );
    let (_, purge) = ran.results.split_once("Purge  ").unwrap();
    let line = purge.lines().find(|line| line.contains("could be freed"));
    assert!(line.unwrap().contains("at least"), "{ran:?}");
    assert_eq!(document["incomplete"], true);
    let purge = &document["overview"]["tools"][2];
    assert_eq!(purge["could_be_freed"]["size"]["certainty"], "at_least");
    assert_eq!(purge["ticked"]["size"]["certainty"], "exact");
    let notes = document["notes"].to_string();
    assert!(notes.contains("1 folder could not be read"), "{notes}");
}

#[test]
fn nothing_is_ticked_or_promised_while_the_settings_cannot_be_used() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    home.create_cache();
    home.write_config("keep = [");
    let ran = run(&home, &engine.host, &[]);
    let start = "warning: the settings cannot be used, so nothing can be removed: ";
    assert!(ran.messages.starts_with(start), "{ran:?}");
    assert!(ran.messages.contains("config.toml' is not valid TOML"));
    assert_eq!(ran.messages.matches("nothing can be removed").count(), 1);
    let total = "Total: not known (the settings cannot be used)\n";
    assert!(ran.results.contains(total), "{ran:?}");
    let document = run_json(&home, &engine.host, &["--json"]);
    for tool in document["overview"]["tools"].as_array().unwrap() {
        assert_eq!(tool["ticked"]["items"], 0, "{tool}");
        assert_eq!(tool["could_be_freed"]["items"], 0, "{tool}");
        let holds_nothing = tool["tool"] == "installer";
        assert!(
            holds_nothing || tool["not_available"].as_u64().unwrap() > 0,
            "{tool}"
        );
    }
}

#[test]
fn each_problem_of_the_settings_ends_its_own_sentence() {
    let home = MadeUpHome::new();
    for (config, end) in [
        (
            "keep = [",
            "is not valid TOML. Correct it, then try again. ",
        ),
        ("keep = 5", "Correct it, then try again. "),
        ("keep = ['a/b']", "or start it with '~'. "),
    ] {
        home.write_config(config);
        let ran = run(&home, "", &[]);
        let expected = format!("{end}'deepwash config' says more\n");
        assert!(ran.messages.contains(&expected), "{ran:?}");
        assert!(!ran.messages.contains(".."), "{ran:?}");
    }
}
