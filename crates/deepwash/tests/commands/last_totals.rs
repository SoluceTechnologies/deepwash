use std::fs;
use std::path::PathBuf;

use deepwash_fake_engine::Stock;

use crate::docker::support::run as run_docker;
use crate::support::{MadeUpHome, is_there};

const BOTH: &str = r#"{"version":1,"totals":[{"tool":"docker","size":{"exact":7},"at":1700000000000},{"tool":"purge","size":{"exact":9},"at":1700000000000}]}"#;

fn remember_both(home: &MadeUpHome) -> PathBuf {
    let folder = home.locate_dirs().cache;
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("last_totals.json");
    fs::write(&file, BOTH).unwrap();
    file
}

#[test]
fn a_removal_as_text_drops_the_remembered_total_of_its_tool_only() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    let file = remember_both(&home);
    let ran = home.run(&["purge", "--apply"]);
    assert!(ran.results.contains("Removed 1 item"), "{ran:?}");
    let left = fs::read_to_string(&file).unwrap();
    assert!(left.contains("docker") && !left.contains("purge"), "{left}");
    remember_both(&home);
    let ran = run_docker(&home, &engine, &["--apply"]);
    assert!(ran.results.contains("Removed 3 items"), "{ran:?}");
    let left = fs::read_to_string(&file).unwrap();
    assert!(left.contains("purge") && !left.contains("docker"), "{left}");
}

#[test]
fn a_removal_never_creates_the_file_of_the_totals() {
    let home = MadeUpHome::new();
    home.create_project("app");
    let ran = home.run(&["purge", "--apply"]);
    assert!(ran.results.contains("Removed 1 item"), "{ran:?}");
    assert!(!is_there(&home.locate_dirs().cache));
}

#[test]
fn what_removes_nothing_leaves_the_totals_as_they_are() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    let file = remember_both(&home);
    for arguments in [
        &["purge"][..],
        &["purge", "--apply", "--dry-run"],
        &["purge", "--apply", "--min-size", "1G"],
        &["--no-tui"],
        &["history"],
    ] {
        home.run(arguments);
        assert_eq!(fs::read_to_string(&file).unwrap(), BOTH, "{arguments:?}");
    }
    run_docker(&home, &engine, &[]);
    assert_eq!(fs::read_to_string(&file).unwrap(), BOTH);
}
