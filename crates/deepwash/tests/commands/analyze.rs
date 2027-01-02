use std::fs;
use std::path::PathBuf;

use serde_json::Value;

#[cfg(unix)]
use crate::support::report_not_run;
use crate::support::{MadeUpHome, create_file, is_there};

fn create_videos(home: &MadeUpHome) -> PathBuf {
    let videos = home.locate(&["videos"]);
    create_file(
        &videos.join("2019").join("may").join("film.mkv"),
        500,
        900_000,
    );
    create_file(&videos.join("2019").join("short.mkv"), 30, 50_000);
    create_file(&videos.join("2020").join("trip.mkv"), 30, 300_000);
    create_file(&videos.join("notes.txt"), 3, 10);
    videos
}

fn list_names(entries: &Value) -> Vec<&str> {
    let entries = entries.as_array().unwrap().iter();
    let names = entries.map(|entry| entry["path"].as_str().unwrap());
    names
        .map(|path| path.rsplit(['/', '\\']).next().unwrap())
        .collect()
}

#[test]
fn analyze_gives_the_tree_to_the_depth_asked() {
    let home = MadeUpHome::new();
    let videos = create_videos(&home);
    let folder = videos.to_str().unwrap();
    let (code, document) = home.run_json(&["analyze", folder]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "analyze");
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["complete"], true);
    assert_eq!(document["cancelled"], false);
    assert!(document.get("dry_run").is_none());
    assert_eq!(document["root"], document["tree"]["path"]);
    assert_eq!(document["errors"], Value::Array(Vec::new()));
    let tree = &document["tree"];
    assert_eq!(tree["state"], "read");
    assert_eq!(tree["files"], 4);
    assert_eq!(tree["size"]["certainty"], "exact");
    assert!(tree["newest"].as_i64().unwrap() > 1_000_000_000);
    assert_eq!(list_names(&tree["folders"]), ["2019", "2020"]);
    assert_eq!(list_names(&tree["files_listed"]), ["notes.txt"]);
    for closed in tree["folders"].as_array().unwrap() {
        assert_eq!(closed["folders"], Value::Null);
        assert_eq!(closed["files_listed"], Value::Null);
        assert!(closed["size"]["bytes"].as_u64().unwrap() >= 300_000);
    }
    assert_eq!(
        list_names(&document["largest"]),
        ["film.mkv", "trip.mkv", "short.mkv", "notes.txt"]
    );
    assert_eq!(list_names(&document["old"]), ["film.mkv"]);

    let (_, deeper) = home.run_json(&["analyze", folder, "--depth", "2"]);
    let inside = &deeper["tree"]["folders"][0];
    assert_eq!(list_names(&inside["folders"]), ["may"]);
    assert_eq!(list_names(&inside["files_listed"]), ["short.mkv"]);
    assert_eq!(inside["folders"][0]["folders"], Value::Null);
}

#[test]
fn without_a_path_the_home_folder_is_analysed_and_nothing_is_written() {
    let home = MadeUpHome::new();
    create_videos(&home);
    let (code, document) = home.run_json(&["analyze"]);
    assert_eq!(code, 0);
    let root = fs::canonicalize(document["root"].as_str().unwrap()).unwrap();
    assert_eq!(root, fs::canonicalize(&home.home).unwrap());
    let ran = home.run(&["analyze", "--depth", "2"]);
    for expected in [
        "videos",
        "2019",
        "Largest files",
        "film.mkv",
        "500 days ago",
    ] {
        assert!(
            ran.results.contains(expected),
            "{expected}: {}",
            ran.results
        );
    }
    let dirs = home.locate_dirs();
    assert!(!is_there(&dirs.state) && !is_there(&dirs.cache));
}

#[cfg(unix)]
#[test]
fn a_partial_walk_says_at_least_and_gives_0() {
    use std::os::unix::fs::PermissionsExt;
    let home = MadeUpHome::new();
    let videos = create_videos(&home);
    let closed = videos.join("2020");
    let allow = |mode| fs::set_permissions(&closed, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    if fs::read_dir(&closed).is_ok() {
        allow(0o700);
        return report_not_run("this user may read everything");
    }
    let ran = home.run(&["analyze", videos.to_str().unwrap()]);
    let (code, document) = home.run_json(&["analyze", videos.to_str().unwrap()]);
    allow(0o700);
    assert_eq!((ran.code, code), (0, 0), "{}", ran.messages);
    assert!(ran.results.contains("at least"), "{}", ran.results);
    assert!(ran.results.contains("cannot be read"), "{}", ran.results);
    assert_eq!(document["complete"], false);
    assert_eq!(document["tree"]["state"], "partly_read");
    assert_eq!(document["tree"]["size"]["certainty"], "at_least");
    let folders = document["tree"]["folders"].as_array().unwrap();
    assert!(folders.iter().any(|folder| folder["state"] == "unreadable"));
}

#[test]
fn a_path_that_is_a_file_gives_2() {
    let home = MadeUpHome::new();
    let file = create_videos(&home).join("notes.txt");
    let missing = home.locate(&["missing"]);
    for path in [file, missing] {
        let ran = home.run(&["analyze", path.to_str().unwrap()]);
        assert_eq!(ran.code, 2, "{}", ran.messages);
        assert!(ran.messages.contains("Give a folder"), "{}", ran.messages);
        let (code, document) = home.run_json(&["analyze", path.to_str().unwrap()]);
        assert_eq!(code, 2);
        assert_eq!(document["command"], "analyze");
        assert_eq!(document["errors"].as_array().unwrap().len(), 1);
        assert!(document.get("tree").is_none());
    }
}

#[test]
fn analyze_refuses_apply() {
    let home = MadeUpHome::new();
    let videos = create_videos(&home);
    let folder = videos.to_str().unwrap();
    for option in ["--apply", "--yes", "--dry-run", "--no-journal"] {
        let ran = home.run(&["analyze", folder, option]);
        assert_eq!(ran.code, 2, "{option}");
        assert!(ran.messages.contains(option), "{}", ran.messages);
    }
    for depth in ["0", "21", "deep"] {
        let ran = home.run(&["analyze", folder, "--depth", depth]);
        assert_eq!(ran.code, 2, "{depth}");
    }
    let misplaced = home.run(&["--depth", "2", "analyze"]);
    assert_eq!(misplaced.code, 2);
    let advice = "deepwash analyze --depth";
    assert!(
        misplaced.messages.contains(advice),
        "{}",
        misplaced.messages
    );
    assert!(is_there(&videos.join("2019").join("may").join("film.mkv")));
}

#[cfg(target_os = "linux")]
#[test]
fn names_are_cleaned_in_text_and_exact_in_json() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let home = MadeUpHome::new();
    let folder = home.locate(&["strange"]);
    let hostile = "red\u{1b}[31m\u{202e}\nname";
    create_file(&folder.join(hostile).join("one"), 1, 100_000);
    create_file(&folder.join(OsStr::from_bytes(b"caf\xe9")), 1, 50_000);
    let ran = home.run(&["analyze", folder.to_str().unwrap()]);
    assert!(
        !ran.results.contains(['\u{1b}', '\u{202e}']),
        "{}",
        ran.results
    );
    assert!(ran.results.contains("red\u{fffd}[31m\u{fffd}\u{fffd}name"));
    let (_, document) = home.run_json(&["analyze", folder.to_str().unwrap()]);
    let entry = &document["tree"]["folders"][0];
    assert!(entry["path"].as_str().unwrap().ends_with(hostile));
    assert!(
        entry["id"]
            .as_str()
            .unwrap()
            .ends_with("red%1B[31m%E2%80%AE%0Aname")
    );
    let file = &document["tree"]["files_listed"][0];
    assert_eq!(file["path"], Value::Null);
    assert!(file["id"].as_str().unwrap().ends_with("caf%E9"));
}

#[test]
fn a_long_folder_is_cut_in_text_and_whole_in_json() {
    let home = MadeUpHome::new();
    let folder = home.locate(&["many"]);
    for index in 0..60 {
        create_file(&folder.join(format!("file-{index}")), 1, 5_000);
    }
    let ran = home.run(&["analyze", folder.to_str().unwrap()]);
    assert!(ran.results.contains("40 more, "), "{}", ran.results);
    let (_, document) = home.run_json(&["analyze", folder.to_str().unwrap()]);
    let files = document["tree"]["files_listed"].as_array().unwrap();
    assert_eq!(files.len(), 60);
}

#[cfg(unix)]
#[test]
fn a_place_that_cannot_be_read_is_named_beyond_the_first_rows() {
    use std::os::unix::fs::PermissionsExt;
    let home = MadeUpHome::new();
    let folder = home.locate(&["many"]);
    for index in 0..30 {
        create_file(&folder.join(format!("file-{index}")), 1, 50_000);
    }
    let closed = folder.join("closed");
    fs::create_dir(&closed).unwrap();
    let allow = |mode| fs::set_permissions(&closed, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    if fs::read_dir(&closed).is_ok() {
        allow(0o700);
        return report_not_run("this user may read everything");
    }
    let ran = home.run(&["analyze", folder.to_str().unwrap()]);
    let alone = home.run(&["analyze", closed.to_str().unwrap()]);
    allow(0o700);
    assert!(ran.results.contains("10 more, "), "{}", ran.results);
    let named = ran.results.lines().find(|line| line.contains("closed"));
    assert!(named.unwrap().contains("cannot be read"), "{}", ran.results);
    assert!(!alone.results.contains("is empty"), "{}", alone.results);
}
