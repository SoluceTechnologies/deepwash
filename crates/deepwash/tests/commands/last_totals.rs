use std::fs;
use std::path::PathBuf;

use deepwash_fake_engine::Stock;

use crate::docker::support::run as run_docker;
#[cfg(target_os = "linux")]
use crate::installer::add_installer;
use crate::support::{MadeUpHome, is_there};

const ALL: &str = r#"{"version":1,"totals":[{"tool":"clean","size":{"exact":5},"at":1700000000000},{"tool":"docker","size":{"exact":7},"at":1700000000000},{"tool":"purge","size":{"exact":9},"at":1700000000000}]}"#;

fn remember_all(home: &MadeUpHome) -> PathBuf {
    let folder = home.locate_dirs().cache;
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("last_totals.json");
    fs::write(&file, ALL).unwrap();
    file
}

#[test]
fn a_removal_as_text_drops_the_remembered_total_of_its_tool_only() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    let file = remember_all(&home);
    let ran = home.run(&["purge", "--apply"]);
    assert!(ran.results.contains("Removed 1 item"), "{ran:?}");
    let left = fs::read_to_string(&file).unwrap();
    assert!(left.contains("docker") && !left.contains("purge"), "{left}");
    remember_all(&home);
    home.create_cache();
    let ran = home.run(&["clean", "--apply"]);
    assert!(ran.results.contains("Removed 1 item"), "{ran:?}");
    let left = fs::read_to_string(&file).unwrap();
    assert!(!left.contains("clean"), "{left}");
    assert!(left.contains("docker") && left.contains("purge"), "{left}");
    remember_all(&home);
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
    let file = remember_all(&home);
    for arguments in [
        &["purge"][..],
        &["purge", "--apply", "--dry-run"],
        &["clean"],
        &["clean", "--apply", "--min-size", "1G"],
        &["rules"],
        &["purge", "--apply", "--min-size", "1G"],
        &["--no-tui"],
        &["history"],
    ] {
        home.run(arguments);
        assert_eq!(fs::read_to_string(&file).unwrap(), ALL, "{arguments:?}");
    }
    run_docker(&home, &engine, &[]);
    assert_eq!(fs::read_to_string(&file).unwrap(), ALL);
}

#[cfg(target_os = "linux")]
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build lists new installers"
)]
fn what_goes_to_the_trash_drops_every_total() {
    let home = MadeUpHome::new();
    let installer = add_installer(&home, "editor.deb");
    let file = remember_all(&home);
    let ran = home.run(&[
        "installer",
        "--apply",
        "--select",
        &home.identify_with("installer", &installer),
    ]);
    assert!(ran.results.contains("Moved to the Trash"), "{ran:?}");
    let left = fs::read_to_string(&file).unwrap();
    for tool in ["clean", "docker", "purge"] {
        assert!(!left.contains(tool), "{left}");
    }
}
