use std::fs;

use serde_json::{Value, json};

use super::{UPDATE, add_a_file_type, find};
use crate::made_up_system::{MadeUpSystem, write};
use crate::owner::{run, run_json};
use crate::support::is_there;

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
        "[x] selected   [ ] not selected   [-] nothing to do, or not available",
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
    assert_eq!(names["command"][1], "flush-caches");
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
    assert_eq!(tools, ["clean", "docker", "purge", "installer"]);
    let (_, caches) = run_json(&system, &["clean"]);
    assert!(caches["items"][0].get("need").is_none(), "{caches:#}");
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
