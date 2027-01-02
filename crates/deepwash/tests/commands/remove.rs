use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use deepwash_core::config::add_keep;
use deepwash_core::model::{Size, Tool};
use deepwash_core::platform::Dirs;
use deepwash_core::run_lock::lock;
use deepwash_core::scan::{LastTotals, save_totals};
use serde_json::Value;

use crate::support::{MadeUpHome, Ran, create_file, is_there};

pub struct Installed {
    pub home: MadeUpHome,
    pub program: PathBuf,
}

impl Installed {
    pub fn new() -> Self {
        Self::in_home(MadeUpHome::new())
    }

    pub fn in_home(home: MadeUpHome) -> Self {
        Self::in_folder(home, &["programs"])
    }

    fn from_homebrew() -> Self {
        let keg = ["brew", "Cellar", "deepwash", "2.0.0"];
        let home = MadeUpHome::new();
        create_file(&home.locate(&keg).join("INSTALL_RECEIPT.json"), 30, 10);
        Self::in_folder(home, &[&keg[..], &["bin"]].concat())
    }

    fn in_folder(home: MadeUpHome, folder: &[&str]) -> Self {
        let name = format!("deepwash{}", std::env::consts::EXE_SUFFIX);
        let program = home.locate(folder).join(name);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::hard_link(env!("CARGO_BIN_EXE_deepwash"), &program).unwrap();
        Self { home, program }
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the test starts the program that it installed in its own made-up home"
    )]
    fn run(&self, arguments: &[&str]) -> Ran {
        let output = Command::new(&self.program)
            .args(arguments)
            .envs(self.home.list_variables())
            .env("PATH", self.home.locate(&["no-programs"]))
            .env_remove("SUDO_UID")
            .current_dir(&self.home.sandbox)
            .output()
            .unwrap();
        Ran {
            code: output.status.code().unwrap(),
            results: String::from_utf8(output.stdout).unwrap(),
            messages: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn use_everything(&self) -> Vec<PathBuf> {
        let dirs = self.home.locate_dirs();
        let target = self.home.create_project("app");
        let ran = self.home.run(&["purge", "--apply"]);
        assert!(!is_there(&target), "{ran:?}");
        add_keep(&dirs, &self.home.locate(&["precious"])).unwrap();
        let total = LastTotals {
            tool: Tool::Purge,
            size: Size::Exact(1),
            at: std::time::SystemTime::now(),
        };
        save_totals(&dirs, &[total]).unwrap();
        vec![
            dirs.config.join("config.toml"),
            dirs.cache.join("last_totals.json"),
            dirs.state.join("config.lock"),
            dirs.state.join("journal.jsonl"),
            dirs.state.join("run.lock"),
        ]
    }
}

fn show(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn check_the_order_of_what_is_left(text: &str, dirs: &Dirs) {
    let (_, left) = text.split_once("Left for you, in this order").unwrap();
    let find = |words: &str| {
        left.find(words)
            .unwrap_or_else(|| panic!("{words}: {text}"))
    };
    let program = find("1. The program:");
    for folder in [&dirs.config, &dirs.state] {
        assert!(program < find(show(folder)), "{text}");
    }
}

#[test]
fn what_homebrew_installed_keeps_its_settings_and_the_order_is_told_before_and_after() {
    let installed = Installed::from_homebrew();
    installed.use_everything();
    let dirs = installed.home.locate_dirs();
    for options in [&["remove"][..], &["remove", "--apply", "--yes"]] {
        let ran = installed.run(options);
        assert_eq!(ran.code, 0, "{ran:?}");
        check_the_order_of_what_is_left(&ran.results, &dirs);
        assert!(ran.results.contains("brew uninstall deepwash"), "{ran:?}");
    }
    assert!(is_there(&dirs.config.join("config.toml")));
    assert!(is_there(&dirs.state.join("journal.jsonl")));
    assert!(!is_there(&dirs.cache) && is_there(&installed.program));
    let ran = installed.run(&["remove", "--apply", "--json"]);
    let document: Value = serde_json::from_str(&ran.results).unwrap();
    let removal = &document["own_removal"];
    assert_eq!(removal["program"]["removed"], false);
    assert_eq!(
        removal["only_without_a_program"].as_array().unwrap().len(),
        2
    );
}

#[test]
fn the_preview_lists_every_file_and_removes_nothing() {
    let installed = Installed::new();
    let files = installed.use_everything();
    for options in [&["remove"][..], &["remove", "--apply", "--dry-run"]] {
        let ran = installed.run(options);
        assert_eq!(ran.code, 0, "{ran:?}");
        for file in files.iter().chain([&installed.program]) {
            assert!(
                ran.results.contains(show(file)),
                "{file:?}:\n{}",
                ran.results
            );
            assert!(is_there(file), "{file:?}");
        }
        assert!(ran.results.contains("Nothing was removed"), "{ran:?}");
    }
}

#[test]
fn a_preview_leaves_no_trace() {
    let installed = Installed::new();
    assert_eq!(installed.run(&["remove"]).code, 0);
    let dirs = installed.home.locate_dirs();
    for folder in [dirs.config, dirs.state, dirs.cache] {
        assert!(!is_there(&folder), "{folder:?}");
    }
}

#[test]
fn everything_that_deepwash_writes_goes_and_nothing_else() {
    let installed = Installed::new();
    installed.use_everything();
    let precious = installed.home.locate(&["precious"]);
    create_file(&precious, 30, 10);
    let ran = installed.run(&["remove", "--apply"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let dirs = installed.home.locate_dirs();
    assert!(!is_there(&dirs.cache) && is_there(&precious), "{ran:?}");
    for place in [&dirs.config, &dirs.state, &installed.program] {
        assert_eq!(is_there(place), cfg!(windows), "{place:?}: {ran:?}");
    }
    if cfg!(windows) {
        check_the_order_of_what_is_left(&ran.results, &dirs);
    }
}

#[test]
fn a_file_of_somebody_else_stays_and_is_named() {
    let installed = Installed::new();
    installed.use_everything();
    let notes = installed.home.locate_dirs().config.join("notes.txt");
    create_file(&notes, 30, 10);
    let ran = installed.run(&["remove", "--apply", "--json"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let document: Value = serde_json::from_str(&ran.results).unwrap();
    let removal = &document["own_removal"];
    assert_eq!(removal["staying"][0]["path"], show(&notes));
    assert_eq!(removal["program"]["removed"], !cfg!(windows));
    let files = removal["files"].as_array().unwrap();
    assert_eq!(files.len(), if cfg!(windows) { 2 } else { 5 });
    assert!(files.iter().all(|file| file["removed"] == true));
    assert!(is_there(&notes));
    let settings = notes.with_file_name("config.toml");
    assert_eq!(is_there(&settings), cfg!(windows));
}

#[test]
fn the_settings_can_stay() {
    let installed = Installed::new();
    installed.use_everything();
    let ran = installed.run(&["remove", "--keep-settings", "--apply"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let dirs = installed.home.locate_dirs();
    assert!(is_there(&dirs.config.join("config.toml")));
    assert!(!is_there(&dirs.cache));
    assert_eq!(is_there(&dirs.state), cfg!(windows));
}

#[test]
fn a_build_folder_is_never_removed() {
    let home = MadeUpHome::new();
    home.write_config("");
    for options in [&["remove"][..], &["remove", "--apply", "--yes"]] {
        let ran = home.run(options);
        assert_eq!(ran.code, 3, "{ran:?}");
        assert!(ran.messages.contains("where Cargo builds"), "{ran:?}");
    }
    assert!(Path::new(env!("CARGO_BIN_EXE_deepwash")).is_file());
    assert!(is_there(&home.locate_dirs().config.join("config.toml")));
    assert!(!is_there(&home.locate_dirs().state));
}

#[test]
fn a_run_that_works_stops_it() {
    let installed = Installed::new();
    let files = installed.use_everything();
    let _works = lock(&installed.home.locate_dirs()).unwrap();
    let ran = installed.run(&["remove", "--apply", "--yes"]);
    assert_eq!(ran.code, 3, "{ran:?}");
    assert!(ran.messages.contains("another run of Deepwash"), "{ran:?}");
    for file in files.iter().chain([&installed.program]) {
        assert!(is_there(file), "{file:?}");
    }
}

#[test]
fn settings_that_cannot_be_used_stop_it() {
    let installed = Installed::new();
    installed.home.write_config("keep = [");
    let ran = installed.run(&["remove", "--apply", "--yes"]);
    assert_eq!(ran.code, 3, "{ran:?}");
    assert!(is_there(&installed.program));
    assert!(is_there(
        &installed.home.locate_dirs().config.join("config.toml")
    ));
}

#[test]
fn an_option_without_effect_is_refused() {
    let home = MadeUpHome::new();
    for options in [
        &["remove", "--yes"][..],
        &["remove", "--apply", "--no-journal"],
        &["remove", "something"],
    ] {
        assert_eq!(home.run(options).code, 2, "{options:?}");
    }
}
