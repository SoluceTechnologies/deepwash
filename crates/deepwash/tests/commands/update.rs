use serde_json::Value;

use crate::made_up_system::MadeUpSystem;
use crate::owner::{run, run_json};
use crate::support::is_there;

const ENTRY: &str = "{\"name\":\"NAME\",\"commit\":{\"sha\":\"0\"}}";

fn make_system(names: &[&str]) -> MadeUpSystem {
    let system = MadeUpSystem::new();
    let tags: Vec<String> = names
        .iter()
        .map(|name| ENTRY.replace("NAME", name))
        .collect();
    let answer = tags.join(",");
    system.add_program(
        "usr/bin/curl",
        &format!("echo \"$*\" > \"$SYSTEM/curl.log\"; printf '%s' '[{answer}]'"),
    );
    system
}

fn read_entry(document: &Value) -> &Value {
    &document["update"]
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_new_version_is_told_with_its_page_and_nothing_is_changed() {
    let system = make_system(&["1.4.0", "99.0.0", "99.0.1-beta.1"]);
    let ran = run(&system, &["update"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let installed = format!("Installed: {}", env!("CARGO_PKG_VERSION"));
    for told in [
        &installed,
        "Newest:    99.0.",
        "/releases/tag/99.0.",
        "Nothing was changed.",
    ] {
        assert!(ran.results.contains(told), "{told}: {}", ran.results);
    }
    assert!(!is_there(&system.home.locate_dirs().state));
    let (code, document) = run_json(&system, &["update"]);
    let entry = read_entry(&document);
    assert_eq!((code, &entry["is_newer"]), (0, &true.into()));
    assert_eq!(entry["installed"], env!("CARGO_PKG_VERSION"));
    assert_eq!(entry["source"], "unknown");
    assert!(document.get("dry_run").is_none());
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn an_older_version_is_never_offered() {
    for (name, told) in [
        ("0.9.0", "Yours is newer than that."),
        (env!("CARGO_PKG_VERSION"), "This is the newest version."),
    ] {
        let system = make_system(&[name]);
        let ran = run(&system, &["update"]);
        assert_eq!(ran.code, 0, "{ran:?}");
        assert!(ran.results.contains(told), "{}", ran.results);
        assert!(!ran.results.contains("To get it"), "{}", ran.results);
        let (_, document) = run_json(&system, &["update"]);
        let entry = read_entry(&document);
        assert_eq!(entry["is_newer"], false);
        assert_eq!(entry["command"], Value::Null);
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn without_a_network_the_installed_version_stays_and_the_cause_is_told() {
    let offline = MadeUpSystem::new();
    offline.add_program("usr/bin/curl", "echo 'curl: (6) no host' >&2; exit 6");
    let logged_out = MadeUpSystem::new();
    logged_out.add_program("usr/bin/curl", "echo '<html>Log in</html>'");
    let without_curl = MadeUpSystem::new();
    for (system, cause) in [
        (offline, "no connection to GitHub"),
        (logged_out, "login page"),
        (without_curl, "curl of the system was not found"),
    ] {
        let ran = run(&system, &["update"]);
        assert_eq!(ran.code, 4, "{ran:?}");
        assert!(ran.messages.contains(cause), "{ran:?}");
        assert!(ran.results.contains("Installed: "), "{ran:?}");
        assert!(ran.results.contains("/releases\n"), "{ran:?}");
        let (code, document) = run_json(&system, &["update"]);
        assert_eq!((code, &read_entry(&document)["newest"]), (4, &Value::Null));
        assert_eq!(read_entry(&document)["is_newer"], Value::Null);
        assert!(
            document["errors"][0]["message"]
                .as_str()
                .unwrap()
                .contains(cause)
        );
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn no_other_command_starts_curl() {
    let system = make_system(&["99.0.0"]);
    for arguments in [
        &[][..],
        &["clean"],
        &["purge"],
        &["status"],
        &["rules"],
        &["history"],
        &["config"],
        &["touchid"],
        &["remove"],
        &["--version"],
    ] {
        run(&system, arguments);
        assert!(!system.has("curl.log"), "{arguments:?}");
    }
    run(&system, &["update"]);
    assert!(system.has("curl.log"));
}

#[test]
fn an_option_that_would_change_something_has_no_effect() {
    let system = make_system(&[]);
    for option in ["--apply", "--yes", "--dry-run", "--no-journal"] {
        let ran = run(&system, &["update", option]);
        assert_eq!(ran.code, 2, "{option}");
        assert!(ran.messages.contains("no effect"), "{ran:?}");
    }
    assert!(!system.has("curl.log"));
}
