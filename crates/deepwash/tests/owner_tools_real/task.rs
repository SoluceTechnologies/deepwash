use deepwash_core::platform::read_elevation;
use serde_json::Value;

use crate::deepwash::{find_item, run};
use crate::expected::fill_home;
use crate::throwaway::Role;
use crate::{LAST_LINE, throwaway};

const START_OF_A_TASK: &str = "task:";

struct ExpectedTask {
    id: &'static str,
    system: &'static str,
    program: &'static str,
    arguments: &'static [&'static str],
    need: &'static str,
}

const EXPECTED: [ExpectedTask; 6] = [
    ExpectedTask {
        id: "file-types",
        system: "linux",
        program: "update-mime-database",
        arguments: &["~/.local/share/mime"],
        need: "needed",
    },
    ExpectedTask {
        id: "applications-for-file-types",
        system: "linux",
        program: "update-desktop-database",
        arguments: &["--quiet", "~/.local/share/applications"],
        need: "needed",
    },
    ExpectedTask {
        id: "dns-cache",
        system: "linux",
        program: "resolvectl",
        arguments: &["flush-caches"],
        need: "on_request",
    },
    ExpectedTask {
        id: "dns-cache",
        system: "macos",
        program: "killall",
        arguments: &["-HUP", "mDNSResponder"],
        need: "on_request",
    },
    ExpectedTask {
        id: "dns-cache",
        system: "windows",
        program: "ipconfig.exe",
        arguments: &["/flushdns"],
        need: "on_request",
    },
    ExpectedTask {
        id: "drive-optimization",
        system: "windows",
        program: "defrag.exe",
        arguments: &["/C", "/O"],
        need: "unknown",
    },
];

pub fn is_about_a_task(role: &Role) -> bool {
    role.rule.starts_with(START_OF_A_TASK)
}

#[test]
fn a_real_task_runs_only_after_it_was_chosen() {
    let role = throwaway::find_role().unwrap_or_else(|reason| panic!("{reason}"));
    let Some(role) = role.filter(is_about_a_task) else {
        return;
    };
    println!(
        "has the rights of the administrator: {:?}",
        read_elevation()
    );
    let id = role.rule.trim_start_matches(START_OF_A_TASK);
    let mut expected = EXPECTED.iter();
    let expected = expected.find(|task| task.id == id && task.system == std::env::consts::OS);
    let expected = expected.unwrap_or_else(|| panic!("'{id}' is not in the list"));
    let preview = run("optimize", &[]);
    let task = find_item(&preview, "items", id);
    let task = task.unwrap_or_else(|| panic!("'{id}' cannot be chosen: {preview:#}"));
    assert_eq!(task["need"], expected.need);
    assert_eq!(task["ticked"], expected.need == "needed");
    let words = task["command"].as_array().unwrap();
    let words: Vec<&str> = words.iter().map(|word| word.as_str().unwrap()).collect();
    let arguments = expected.arguments.iter().map(|word| fill_home(word));
    let arguments: Vec<String> = arguments.collect();
    let (command, given) = words.split_at(words.len() - arguments.len());
    assert!(
        command.last().unwrap().ends_with(expected.program),
        "{words:?}"
    );
    assert_eq!(given, arguments);
    let others = preview["items"].as_array().unwrap().iter();
    let others = others.filter(|other| other["ticked"] == true && other["id"] != id);
    let others = others.flat_map(|other| ["--exclude", other["id"].as_str().unwrap()]);
    let options = ["--apply", "--yes", "--select", id]
        .into_iter()
        .chain(others);
    let document = run("optimize", &options.collect::<Vec<_>>());
    let result = find_item(&document, "items", id).unwrap()["result"].clone();
    assert_eq!(result["outcome"], "done", "{document:#}");
    assert_eq!(document["errors"], Value::Array(Vec::new()));
    println!("\n{LAST_LINE}");
}
