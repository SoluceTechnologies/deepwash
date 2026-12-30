use std::fs;
use std::path::Path;

use deepwash_core::run_lock::lock;

#[cfg(unix)]
use crate::support::report_not_run;
use crate::support::{MadeUpHome, NOTHING_REMOVED, is_there};

pub struct Obstacle {
    #[cfg(windows)]
    _opened: fs::File,
    #[cfg(unix)]
    folder: std::path::PathBuf,
}

impl Obstacle {
    #[cfg(unix)]
    pub fn create(target: &Path) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt;
        let folder = target.parent().unwrap().to_path_buf();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        let obstacle = Self { folder };
        if fs::write(obstacle.folder.join("probe"), "").is_ok() {
            report_not_run("this user may write everywhere");
            return None;
        }
        Some(obstacle)
    }

    #[cfg(windows)]
    pub fn create(target: &Path) -> Option<Self> {
        use std::os::windows::fs::OpenOptionsExt;
        let file = target.join("debug").join("app");
        let opened = fs::File::options().read(true).share_mode(1).open(file);
        Some(Self {
            _opened: opened.unwrap(),
        })
    }
}

#[cfg(unix)]
impl Drop for Obstacle {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.folder, fs::Permissions::from_mode(0o700));
    }
}

#[test]
fn one_failed_item_exits_1() {
    let home = MadeUpHome::new();
    let stuck = home.create_project("stuck");
    let free = home.create_project("free");
    let Some(_obstacle) = Obstacle::create(&stuck) else {
        return;
    };
    let ran = home.run(&["purge", "--apply"]);
    assert_eq!(ran.code, 1, "{}{}", ran.results, ran.messages);
    assert!(is_there(&stuck));
    assert!(!is_there(&free));
    assert!(ran.results.contains("failed"), "{}", ran.results);
    assert!(ran.results.contains("cannot be removed"), "{}", ran.results);
}

#[test]
fn broken_config_blocks_apply_but_not_preview() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    home.write_config("keep = [");
    let preview = home.run(&["purge"]);
    assert_eq!(preview.code, 0);
    assert!(preview.results.contains("app"));
    assert!(preview.messages.contains("config.toml"));
    assert_eq!(preview.results.lines().last(), Some(NOTHING_REMOVED));
    let ran = home.run(&["purge", "--apply", "--yes"]);
    assert_eq!(ran.code, 3);
    assert!(ran.messages.contains("config.toml"), "{}", ran.messages);
    assert!(is_there(&target));
}

#[test]
fn an_unknown_config_key_is_a_warning() {
    let home = MadeUpHome::new();
    home.write_config("kep = []");
    let ran = home.run(&["purge"]);
    assert_eq!(ran.code, 0);
    assert!(ran.messages.contains("'kep'"), "{}", ran.messages);
}

#[test]
fn unwritable_journal_refuses_in_script() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    fs::create_dir_all(home.locate_dirs().state.join("journal.jsonl")).unwrap();
    let ran = home.run(&["purge", "--apply", "--yes"]);
    assert_eq!(ran.code, 3);
    assert!(ran.messages.contains("--no-journal"), "{}", ran.messages);
    assert!(is_there(&target));
    let ran = home.run(&["purge", "--apply", "--no-journal"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.messages.contains("journal"));
    assert!(!is_there(&target));
}

#[test]
fn no_journal_still_writes_a_journal_that_works() {
    let home = MadeUpHome::new();
    home.create_project("app");
    assert_eq!(home.run(&["purge", "--apply", "--no-journal"]).code, 0);
    let history = home.run(&["history"]);
    assert!(history.results.contains("app"), "{}", history.results);
}

#[test]
fn a_second_run_says_at_once_that_another_one_removes() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let held = lock(&home.locate_dirs()).unwrap();
    let ran = home.run(&["purge", "--apply", "--no-journal"]);
    assert_eq!(ran.code, 3);
    let expected =
        "another run of Deepwash is removing files, or waits for an answer in another terminal";
    assert!(ran.messages.contains(expected), "{}", ran.messages);
    assert!(ran.results.is_empty(), "{}", ran.results);
    assert_eq!(home.run(&["purge"]).code, 0);
    assert!(is_there(&target));
    drop(held);
    assert_eq!(home.run(&["purge", "--apply"]).code, 0);
    assert!(!is_there(&target));
}

#[test]
fn an_unusable_sandbox_refuses_the_removal() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    for sandbox in ["", "relative"] {
        let mut command = home.command();
        command.env("DEEPWASH_SANDBOX", sandbox);
        let output = command.args(["purge", "--apply"]).output().unwrap();
        assert_eq!(output.status.code(), Some(3));
    }
    assert!(is_there(&target));
}

#[test]
fn a_misspelled_setting_stops_the_removal_and_not_the_list() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    home.write_config("kept = [\"~/Projects/app\"]\n");
    let listed = home.run(&["purge"]);
    assert_eq!(listed.code, 0);
    assert!(listed.results.contains("[x]"), "{}", listed.results);
    let warning = "Did you mean 'keep'?";
    assert!(listed.messages.contains(warning), "{}", listed.messages);
    let refused = home.run(&["purge", "--apply", "--yes"]);
    assert_eq!(refused.code, 3, "{}", refused.messages);
    assert!(refused.messages.contains(warning), "{}", refused.messages);
    assert!(is_there(&target));
    let shown = home.run(&["config"]);
    assert_eq!(shown.code, 3);
    assert!(shown.messages.contains(warning), "{}", shown.messages);
}

#[test]
fn settings_that_cannot_be_used_say_once_that_nothing_goes() {
    let home = MadeUpHome::new();
    home.create_project("app");
    for text in ["keep = [", "kept = []"] {
        home.write_config(text);
        for arguments in [&["purge", "--apply", "--yes"][..], &["config"]] {
            let ran = home.run(arguments);
            assert_eq!(ran.code, 3);
            let messages = ran.messages.to_lowercase();
            let count = ["nothing can be removed", "nothing was removed"]
                .map(|sentence| messages.matches(sentence).count());
            assert_eq!(count.iter().sum::<usize>(), 1, "{messages}");
        }
    }
}
