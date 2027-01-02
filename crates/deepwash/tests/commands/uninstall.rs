use std::fs::{self, File};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::made_up_system::{MadeUpSystem, write};
use crate::support::{PROGRAM, Ran, create_file, is_there};

const REFERENCE: &str = "org.acme.Draw/x86_64/stable";
const DRAW: &str = "application:flatpak-user:org.acme.Draw/x86_64/stable";
const FLATPAK: &str = "echo \"$*\" >> \"$SYSTEM/flatpak.log\"
/bin/rm -r \"$FLATPAK_USER_DIR/app/${5#app/}\"
/bin/mkdir -p \"$HOME/.var/app/org.acme.Draw/data\"";

pub struct Applications {
    pub system: MadeUpSystem,
}

impl Applications {
    pub fn new() -> Self {
        let system = MadeUpSystem::new();
        system.add_program("user-bin/flatpak", FLATPAK);
        let applications = Self { system };
        applications.install("org.acme.Draw");
        applications.install("org.acme.Notes");
        applications
    }

    pub fn install(&self, name: &str) {
        let place = [
            ".local", "share", "flatpak", "app", name, "x86_64", "stable",
        ];
        let place = self.system.home.locate(&place);
        let deployment = place.join("0".repeat(64));
        fs::create_dir_all(deployment.join("files")).unwrap();
        fs::write(deployment.join("files").join("program"), vec![1; 5_000]).unwrap();
        std::os::unix::fs::symlink("0".repeat(64), place.join("active")).unwrap();
    }

    pub fn is_installed(&self, name: &str) -> bool {
        let place = [
            ".local", "share", "flatpak", "app", name, "x86_64", "stable",
        ];
        is_there(&self.system.home.locate(&place))
    }

    pub fn leave_behind(&self, name: &str) -> PathBuf {
        let folder = self.system.home.locate(&[".var", "app", name]);
        fs::create_dir_all(folder.join("config")).unwrap();
        fs::write(folder.join("config").join("settings"), "made-up").unwrap();
        folder
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the tests start the program that they check"
    )]
    pub fn run(&self, arguments: &[&str]) -> Ran {
        let mut command = self.system.home.isolate(Command::new(PROGRAM));
        command.env("DEEPWASH_TEST_SYSTEM", &self.system.root);
        let usual = self.system.home.locate(&[".local", "share"]);
        command.env("XDG_DATA_HOME", usual);
        command.current_dir("/");
        let output = command.args(arguments).output().unwrap();
        Ran {
            code: output.status.code().unwrap(),
            results: String::from_utf8(output.stdout).unwrap(),
            messages: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn read_document(&self, arguments: &[&str]) -> Value {
        serde_json::from_str(&self.run(arguments).results).unwrap()
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn the_list_names_applications_and_selects_nothing() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.acme.Draw");
    let ran = applications.run(&["uninstall"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    let text = &ran.results;
    assert!(text.contains("Can be uninstalled"), "{text}");
    let draw = text.find("org.acme.Draw").unwrap();
    let data_line = text.find(write(&data)).unwrap();
    assert!(draw < data_line, "{text}");
    for missing in ["[x]  ", "Starts: ", "May go too"] {
        assert!(!text.contains(missing), "{missing}: {text}");
    }
    let end = "Nothing was removed, because no item is selected.";
    assert_eq!(text.lines().last(), Some(end));
    assert!(applications.is_installed("org.acme.Draw"));
    assert!(!applications.system.has("flatpak.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_named_application_shows_everything_and_goes_only_with_apply() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.acme.Draw");
    for name in ["ORG.acme.draw", REFERENCE, DRAW] {
        let ran = applications.run(&["uninstall", name]);
        assert_eq!(ran.code, 0, "{}", ran.messages);
        let text = &ran.results;
        for part in [
            "[x]",
            DRAW,
            "Starts: ",
            "May go too: a runtime",
            "Not shown, because you named others: 1 item",
            write(&data),
            "goes only when you give its full path to --select",
            "Nothing was removed. Use --apply to remove.",
        ] {
            assert!(text.contains(part), "{name}, {part}: {text}");
        }
        assert!(!text.contains("Notes"), "{text}");
    }
    assert!(applications.is_installed("org.acme.Draw"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn an_application_goes_with_what_was_chosen_and_the_result_names_the_rest() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.acme.Draw");
    let ran = applications.run(&["uninstall", "org.acme.Draw", "--apply"]);
    assert_eq!(ran.code, 0, "{}{}", ran.messages, ran.results);
    assert!(!applications.is_installed("org.acme.Draw"));
    assert!(applications.is_installed("org.acme.Notes") && is_there(&data));
    let log = applications.system.read("flatpak.log");
    let expected = format!("uninstall --noninteractive --no-related --user app/{REFERENCE}\n");
    assert_eq!(log, expected);
    let kept = format!("Still there, and not selected: {}", data.display());
    assert!(ran.results.contains(&kept), "{}", ran.results);

    let data = applications.leave_behind("org.acme.Notes");
    let words = ["uninstall", "org.acme.Notes", "--select", write(&data)];
    let document = applications.read_document(&[&words[..], &["--apply", "--json"]].concat());
    assert_eq!(document["totals"]["removal"]["removed"], 1, "{document:#}");
    assert_eq!(document["totals"]["removal"]["trashed"], 1);
    let items = document["items"].as_array().unwrap();
    let leftover = items.iter().find(|item| item["path"] == write(&data));
    let leftover = leftover.unwrap();
    assert_eq!(leftover["result"]["outcome"], "trashed");
    let owner = "application:flatpak-user:org.acme.Notes/x86_64/stable";
    assert_eq!(leftover["leftover_of"][0], owner);
    assert_eq!(items[0]["source"], "flatpak-user");
    assert!(!is_there(&data));
    let trash = [".local", "share", "Trash", "files", "org.acme.Notes"];
    assert!(is_there(&applications.system.home.locate(&trash)));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn what_appears_during_the_removal_stays_and_is_named() {
    let applications = Applications::new();
    let words = ["uninstall", "org.acme.Draw", "--apply", "--json"];
    let document = applications.read_document(&words);
    let data = applications
        .system
        .home
        .locate(&[".var", "app", "org.acme.Draw"]);
    assert!(is_there(&data));
    let still_there = &document["totals"]["removal"]["still_there"];
    assert_eq!(still_there[0]["path"], write(&data), "{document:#}");
    assert_eq!(still_there[0]["was_shown"], false);
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn an_application_that_stays_keeps_its_data() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.acme.Draw");
    applications
        .system
        .add_program("user-bin/flatpak", "echo made-up refusal >&2; exit 1");
    let words = [
        "uninstall",
        "org.acme.Draw",
        "--select",
        write(&data),
        "--apply",
    ];
    let ran = applications.run(&words);
    assert_eq!(ran.code, 1, "{}", ran.results);
    assert!(ran.results.contains("made-up refusal"), "{}", ran.results);
    assert!(ran.results.contains("must go first"), "{}", ran.results);
    assert!(is_there(&data) && applications.is_installed("org.acme.Draw"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_leftover_without_its_application_is_refused() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.acme.Draw");
    let ran = applications.run(&["uninstall", "--select", write(&data), "--apply"]);
    assert_eq!(ran.code, 3, "{}", ran.results);
    assert!(ran.messages.contains("org.acme.Draw"), "{}", ran.messages);
    assert!(is_there(&data) && applications.is_installed("org.acme.Draw"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_name_that_fits_several_applications_or_none_removes_nothing() {
    let applications = Applications::new();
    let place = ["app", "org.acme.Draw", "x86_64", "beta"];
    let installation = applications
        .system
        .home
        .locate(&[".local", "share", "flatpak"]);
    let beta = place
        .iter()
        .fold(installation, |folder, name| folder.join(name));
    fs::create_dir_all(beta.join("0".repeat(64)).join("files")).unwrap();
    std::os::unix::fs::symlink("0".repeat(64), beta.join("active")).unwrap();
    let several = applications.run(&["uninstall", "org.acme.Draw", "--apply", "--yes"]);
    assert_eq!(several.code, 2, "{}", several.results);
    for part in ["fits 2 applications", DRAW, "x86_64/beta"] {
        assert!(several.messages.contains(part), "{}", several.messages);
    }
    let none = applications.run(&["uninstall", "org.acme", "--apply", "--yes"]);
    assert_eq!(none.code, 2);
    assert!(none.messages.contains("no application has the name"));
    assert!(!applications.system.has("flatpak.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn an_excluded_application_stays_although_it_is_named() {
    let applications = Applications::new();
    let words = ["uninstall", "org.acme.Draw", "--exclude", DRAW, "--apply"];
    let ran = applications.run(&words);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(applications.is_installed("org.acme.Draw"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn options_that_make_no_sense_here_are_unknown() {
    let applications = Applications::new();
    for option in [
        "--min-size=1M",
        "--older-than=3",
        "--permanent",
        "--with-data",
    ] {
        let ran = applications.run(&["uninstall", "org.acme.Draw", option, "--apply"]);
        assert_eq!(ran.code, 2, "{option}");
    }
    assert!(applications.is_installed("org.acme.Draw"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn data_that_holds_a_cache_goes_with_it_when_only_the_data_is_named() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.acme.Draw");
    fs::create_dir(data.join("cache")).unwrap();
    fs::write(data.join("cache").join("entry"), "made-up").unwrap();
    let words = [
        "uninstall",
        "org.acme.Draw",
        "--select",
        write(&data),
        "--apply",
    ];
    let ran = applications.run(&words);
    assert_eq!(ran.code, 0, "{}{}", ran.messages, ran.results);
    assert!(!is_there(&data.join("cache")) && !is_there(&data.join("config")));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_manager_that_removes_nothing_is_a_failure_that_says_so() {
    let applications = Applications::new();
    let system = &applications.system;
    system.add_program("user-bin/flatpak", "exit 0");
    let ran = applications.run(&["uninstall", "org.acme.Draw", "--apply"]);
    assert_eq!(ran.code, 1, "{}", ran.results);
    assert!(ran.results.contains("still installed"), "{}", ran.results);
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn what_a_gone_application_left_is_listed_last_and_named_by_its_identifier() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.gone.Paint");
    let plant = || {
        create_file(&data.join("config").join("settings"), 40, 100);
        for folder in [data.join("config"), data.clone()] {
            let date = SystemTime::now() - Duration::from_secs(40 * 24 * 60 * 60);
            File::open(folder).unwrap().set_modified(date).unwrap();
        }
    };
    plant();
    let text = applications.run(&["uninstall"]).results;
    let (_, group) = text
        .split_once("Left behind by applications that are gone")
        .unwrap();
    for part in ["org.gone.Paint, changed 40 days ago", write(&data)] {
        assert!(group.contains(part), "{part}: {text}");
    }
    assert!(!group.contains("org.acme"), "{text}");
    let document = applications.read_document(&["uninstall", "org.gone.paint", "--json"]);
    let item = &document["items"][0];
    assert_eq!(item["source"], Value::Null, "{document:#}");
    assert_eq!(item["leftover_of"], serde_json::json!([]));
    assert_eq!(
        (&item["ticked"], &item["method"]),
        (&true.into(), &"trash".into())
    );
    assert!(is_there(&data));
    let ran = applications.run(&["uninstall", "org.gone.Paint", "--apply"]);
    assert_eq!(ran.code, 0, "{}{}", ran.messages, ran.results);
    assert!(!is_there(&data) && applications.is_installed("org.acme.Draw"));
    plant();
    applications.install("org.gone.Paint");
    let ran = applications.run(&["uninstall", "org.gone.Paint", "--no-tui"]);
    assert!(!ran.results.contains("applications that are gone"));
    assert!(is_there(&data));
}
