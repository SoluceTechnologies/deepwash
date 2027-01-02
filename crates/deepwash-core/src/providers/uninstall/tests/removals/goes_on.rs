use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::fixtures::{APT, Removals};

const IS_THE_ONE_TO_KILL: &str = "DEEPWASH_TEST_IS_KILLED_WHILE_IT_REMOVES";
const OWN_NAME: &str = "providers::uninstall::tests::removals::goes_on::a_removal_ends_by_itself_when_deepwash_is_killed";
const WORKS_FOR_A_WHILE: &str = ": > started
while [ ! -e may-end ]; do echo working; echo working >&2; /bin/sleep 0.01; done
echo \"$name\" >> order";

#[test]
fn a_removal_ends_by_itself_when_deepwash_is_killed() {
    if env::var_os(IS_THE_ONE_TO_KILL).is_some() {
        return remove_slowly();
    }
    let folder = TempDir::new().unwrap();
    let mut deepwash = Command::new(env::current_exe().unwrap())
        .args(["--exact", OWN_NAME])
        .env(IS_THE_ONE_TO_KILL, "yes")
        .env("TMPDIR", folder.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_until(|| find_system(folder.path()).is_some_and(|root| root.join("started").exists()));
    deepwash.kill().unwrap();
    deepwash.wait().unwrap();
    let root = find_system(folder.path()).unwrap();
    thread::sleep(Duration::from_millis(100));
    assert!(
        fs::read_to_string(root.join("installed"))
            .unwrap()
            .contains("draw")
    );
    fs::write(root.join("may-end"), "").unwrap();
    wait_until(|| fs::read_to_string(root.join("installed")).is_ok_and(|left| left.is_empty()));
}

fn remove_slowly() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "");
    let slow = APT.replace("echo \"$name\" >> order", WORKS_FOR_A_WHILE);
    removals.system.add_system_program("apt-get", &slow);
    removals.apply(&["draw"]);
}

fn find_system(folder: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?.flatten();
    let mut roots = entries.map(|entry| entry.path().join("system"));
    roots.find(|root| root.is_dir())
}

fn wait_until(has_come: impl Fn() -> bool) {
    let begun = Instant::now();
    while !has_come() {
        assert!(begun.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(10));
    }
}
