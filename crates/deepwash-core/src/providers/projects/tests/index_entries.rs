use std::time::{Duration, SystemTime};

use crate::platform::Meta;
use crate::providers::projects::index_entries::read_index_entries;

const ANSWER: &str = "100644 78981922613b2afb6025042ff6bd878ac1994e85 0\tsrc/a b\n  ctime.rs\0  ctime: 1:2\n  mtime: 1000:500\n  dev: 49\tino: 11\n  uid: 1000\tgid: 1000\n  size: 7\tflags: 0\n160000 61780798228d17af2d34fce4cfbdf35556832472 0\tinner\0  ctime: 0:0\n  mtime: 0:0\n  dev: 0\tino: 0\n  uid: 0\tgid: 0\n  size: 0\tflags: 0\n";

fn build(seconds: u64, nanoseconds: u32, len: u64) -> Meta {
    Meta {
        modified: at(seconds, nanoseconds),
        len,
        ..Meta::of_a_mount_point()
    }
}

fn at(seconds: u64, nanoseconds: u32) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(seconds, nanoseconds)
}

#[test]
fn each_file_of_the_index_keeps_its_exact_name_and_version() {
    let entries = read_index_entries(ANSWER.as_bytes()).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path, b"src/a b\n  ctime.rs");
    let version = b"100644 78981922613b2afb6025042ff6bd878ac1994e85 0";
    assert_eq!(entries[0].version, version);
    assert!(!entries[0].is_another_repository() && entries[1].is_another_repository());
    assert_eq!(read_index_entries(b""), Some(Vec::new()));
}

#[test]
fn an_answer_in_another_form_is_no_answer() {
    for wrong in [
        ANSWER.replace("mtime", "time"),
        ANSWER.replace("1000:500", "1000"),
        ANSWER.replace("size: 7\tflags: 0", "size: many\tflags: 0"),
        ANSWER.replace('\0', "\n"),
        ANSWER.replace(" 0\tsrc", " 0 src"),
        ANSWER[..ANSWER.len() - 1].into(),
    ] {
        assert_eq!(read_index_entries(wrong.as_bytes()), None, "{wrong}");
    }
}

#[test]
fn a_file_is_unchanged_only_when_its_date_its_size_and_the_index_say_so() {
    let entries = read_index_entries(ANSWER.as_bytes()).unwrap();
    let is_unchanged = |meta: Meta, index| entries[0].is_surely_unchanged(&meta, index);
    let later = at(1_001, 0);
    assert!(is_unchanged(build(1_000, 500, 7), later));
    assert!(!is_unchanged(build(1_000, 600, 7), later));
    assert!(!is_unchanged(build(1_001, 500, 7), later));
    assert!(!is_unchanged(build(1_000, 500, 8), later));
    for too_early in [at(1_000, 500), at(1_000, 0), at(999, 0)] {
        assert!(!is_unchanged(build(1_000, 500, 7), too_early));
    }
}

#[test]
fn an_index_that_holds_whole_seconds_is_compared_by_whole_seconds() {
    let answer = ANSWER.replace("1000:500", "1000:0");
    let entries = read_index_entries(answer.as_bytes()).unwrap();
    let is_unchanged = |meta: Meta, index| entries[0].is_surely_unchanged(&meta, index);
    assert!(is_unchanged(build(1_000, 77, 7), at(1_001, 0)));
    assert!(!is_unchanged(build(1_000, 77, 7), at(1_000, 900)));
    assert!(!is_unchanged(build(1_001, 0, 7), at(1_002, 0)));
}
