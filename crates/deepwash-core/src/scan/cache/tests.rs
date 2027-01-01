use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tempfile::TempDir;

use super::{
    LastTotals, forget_total, is_trusted, load_totals, locate_totals, remember_total, save_totals,
    save_when_mine,
};
use crate::model::{Size, Tool};
use crate::platform::{Dirs, Kind, metadata};
use crate::test_dirs::make_dirs;

fn open() -> (TempDir, Dirs, PathBuf) {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    let file = locate_totals(&dirs);
    (sandbox, dirs, file)
}

fn describe(tool: Tool, size: Size) -> LastTotals {
    let at = UNIX_EPOCH + Duration::from_millis(1_700_000_000_123);
    LastTotals { tool, size, at }
}

fn write(file: &PathBuf, contents: &[u8]) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
}

fn list_names(dirs: &Dirs) -> Vec<String> {
    let entries = fs::read_dir(&dirs.cache).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    names.collect()
}

#[test]
fn totals_come_back_with_their_certainty_and_their_date() {
    let (_sandbox, dirs, _) = open();
    assert_eq!(load_totals(&dirs), []);
    for size in [Size::Exact(7), Size::AtLeast(u64::MAX), Size::Estimated(0)] {
        let totals = Tool::ALL.map(|tool| describe(tool, size));
        save_totals(&dirs, &totals).unwrap();
        assert_eq!(load_totals(&dirs), totals);
    }
    assert_eq!(list_names(&dirs).len(), 1);
}

#[test]
fn a_size_that_is_not_known_is_not_kept() {
    let (_sandbox, dirs, _) = open();
    for size in [Size::Unknown, Size::AtLeast(0)] {
        save_totals(&dirs, &[describe(Tool::Docker, size)]).unwrap();
        assert_eq!(load_totals(&dirs), []);
    }
}

#[test]
fn corrupt_cache_is_ignored() {
    let (_sandbox, dirs, file) = open();
    let totals = [describe(Tool::Purge, Size::Exact(9))];
    save_totals(&dirs, &totals).unwrap();
    let whole = fs::read(&file).unwrap();
    let text = String::from_utf8(whole.clone()).unwrap();
    let too_long = [&whole[..], &vec![b' '; 100_000]].concat();
    let damaged: [&[u8]; 9] = [
        b"",
        b"null",
        b"[]",
        b"\xff\xfe\x00",
        &whole[..whole.len() / 2],
        &too_long,
        &text.replace("\"version\":1", "\"version\":2").into_bytes(),
        &text.replace("purge", "washing").into_bytes(),
        &text
            .replace("1700000000123", "18446744073709551615")
            .into_bytes(),
    ];
    for contents in damaged {
        write(&file, contents);
        assert_eq!(
            load_totals(&dirs),
            [],
            "{:?}",
            String::from_utf8_lossy(&contents[..contents.len().min(200)])
        );
        save_totals(&dirs, &totals).unwrap();
        assert_eq!(load_totals(&dirs), totals);
    }
}

#[test]
fn an_old_cache_file_with_two_tools_is_still_read() {
    let (_sandbox, dirs, file) = open();
    let known = [
        describe(Tool::Docker, Size::Estimated(7)),
        describe(Tool::Purge, Size::AtLeast(9)),
    ];
    let docker = r#"{"tool":"docker","size":{"estimated":7},"at":1700000000123}"#;
    let purge = r#"{"tool":"purge","size":{"at_least":9},"at":1700000000123}"#;
    let later = r#"{"tool":"washing","size":{"exact":5},"at":1700000000123}"#;
    for totals in [
        format!("{docker},{purge}"),
        format!("{docker},{later},{purge}"),
    ] {
        let contents = format!(r#"{{"version":1,"totals":[{totals}]}}"#);
        write(&file, contents.as_bytes());
        assert_eq!(load_totals(&dirs), known);
    }
}

#[test]
fn a_total_from_the_future_is_ignored() {
    let (_sandbox, dirs, _) = open();
    let mut total = describe(Tool::Purge, Size::Exact(9));
    total.at = SystemTime::now() + Duration::from_secs(3_600);
    save_totals(&dirs, &[total]).unwrap();
    assert_eq!(load_totals(&dirs), []);
}

#[test]
fn a_folder_at_the_place_of_the_cache_is_ignored_and_left_alone() {
    let (_sandbox, dirs, file) = open();
    fs::create_dir_all(file.join("precious")).unwrap();
    assert_eq!(load_totals(&dirs), []);
    assert!(save_totals(&dirs, &[describe(Tool::Purge, Size::Exact(9))]).is_err());
    assert!(file.join("precious").is_dir());
    assert_eq!(list_names(&dirs).len(), 1);
}

#[test]
fn only_a_plain_file_of_mine_is_trusted() {
    let (_sandbox, dirs, file) = open();
    save_totals(&dirs, &[]).unwrap();
    let mut found = metadata(&file).unwrap();
    assert!(is_trusted(&found));
    for owner in [Some(false), None] {
        found.owner_is_me = owner;
        assert!(!is_trusted(&found));
    }
    found.owner_is_me = Some(true);
    for kind in [Kind::Symlink, Kind::Dir, Kind::Other] {
        found.kind = kind;
        assert!(!is_trusted(&found));
    }
}

#[test]
fn nothing_is_written_in_a_folder_of_another_account() {
    let (sandbox, dirs, _) = open();
    let theirs = sandbox.path().to_path_buf();
    let is_mine = |place: &std::path::Path| place != theirs;
    let totals = [describe(Tool::Purge, Size::Exact(9))];
    let refusal = save_when_mine(&dirs, &totals, is_mine).unwrap_err();
    assert_eq!(refusal.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(!dirs.cache.exists());
    fs::create_dir(&dirs.cache).unwrap();
    save_when_mine(&dirs, &totals, is_mine).unwrap();
}

#[cfg(unix)]
#[test]
fn a_link_is_ignored_and_replaced_without_touching_its_target() {
    use std::os::unix::fs::symlink;

    let (sandbox, dirs, file) = open();
    let totals = [describe(Tool::Purge, Size::Exact(9))];
    save_totals(&dirs, &totals).unwrap();
    let elsewhere = sandbox.path().join("elsewhere");
    fs::copy(&file, &elsewhere).unwrap();
    let before = fs::read(&elsewhere).unwrap();
    for target in [elsewhere.clone(), sandbox.path().join("missing")] {
        fs::remove_file(&file).unwrap();
        symlink(&target, &file).unwrap();
        assert_eq!(load_totals(&dirs), []);
        save_totals(&dirs, &[describe(Tool::Docker, Size::Exact(1))]).unwrap();
        assert_eq!(metadata(&file).unwrap().kind, Kind::File);
    }
    assert_eq!(fs::read(&elsewhere).unwrap(), before);
    assert!(!sandbox.path().join("missing").exists());
}

#[cfg(unix)]
#[test]
fn the_cache_is_private_to_its_owner() {
    use std::os::unix::fs::PermissionsExt;

    let (_sandbox, dirs, file) = open();
    write(&file, b"open to everyone");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o666)).unwrap();
    save_totals(&dirs, &[]).unwrap();
    let read_mode = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(read_mode(&file), 0o600);
    assert_eq!(read_mode(&dirs.cache), 0o700);
}

#[cfg(unix)]
#[test]
fn nothing_is_written_through_a_link_to_a_folder_of_another_account() {
    use std::os::unix::fs::symlink;

    let (sandbox, dirs, _) = open();
    let theirs = sandbox.path().join("theirs");
    fs::create_dir(&theirs).unwrap();
    let real = fs::canonicalize(&theirs).unwrap();
    symlink(&theirs, &dirs.cache).unwrap();
    let totals = [describe(Tool::Purge, Size::Exact(9))];
    let is_mine = |place: &std::path::Path| place != real;
    let refusal = save_when_mine(&dirs, &totals, is_mine).unwrap_err();
    assert_eq!(refusal.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(fs::read_dir(&theirs).unwrap().count(), 0);
    save_when_mine(&dirs, &totals, |_| true).unwrap();
    assert_eq!(load_totals(&dirs), totals);
}

#[test]
fn a_total_is_forgotten_alone_and_nothing_is_created_for_it() {
    let (_sandbox, dirs, file) = open();
    forget_total(&dirs, Tool::Purge).unwrap();
    assert!(!dirs.cache.exists());
    write(&file, b"damaged");
    forget_total(&dirs, Tool::Purge).unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"damaged");
    let docker = describe(Tool::Docker, Size::Exact(1));
    remember_total(&dirs, docker).unwrap();
    remember_total(&dirs, describe(Tool::Purge, Size::Exact(2))).unwrap();
    let newer = describe(Tool::Purge, Size::Exact(3));
    remember_total(&dirs, newer).unwrap();
    assert_eq!(load_totals(&dirs), [docker, newer]);
    forget_total(&dirs, Tool::Purge).unwrap();
    assert_eq!(load_totals(&dirs), [docker]);
}

#[test]
fn totals_changed_at_the_same_time_are_all_kept() {
    let (_sandbox, dirs, _) = open();
    for _ in 0..50 {
        remember_total(&dirs, describe(Tool::Purge, Size::Exact(1))).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| forget_total(&dirs, Tool::Purge).unwrap());
            scope.spawn(|| {
                remember_total(&dirs, describe(Tool::Docker, Size::Exact(2))).unwrap();
            });
        });
        assert_eq!(load_totals(&dirs), [describe(Tool::Docker, Size::Exact(2))]);
    }
}
