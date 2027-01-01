use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::add_bundle;
use crate::applications::macos::last_use::read_last_use;
use crate::applications::macos::list;
use crate::applications::tests::machine::{TestMachine, find};
use crate::exec::LAST_USE;

const NOON: u64 = 1_780_315_200;

fn at_second(second: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(second)
}

#[test]
fn the_date_of_the_last_use_is_read() {
    let now = at_second(NOON + 1_000_000);
    let read = |answer: &str| read_last_use(answer.as_bytes(), now);
    assert_eq!(read("2026-06-01 12:00:00 +0000"), Some(at_second(NOON)));
    for doubtful in [
        "(null)",
        "",
        "2026-06-01 12:00:00 +0200",
        "2027-06-01 12:00:00 +0000",
        "1970-01-01 00:00:00 +0000",
        "2026-13-01 12:00:00 +0000",
        "/Applications/Draw.app: could not find",
    ] {
        assert_eq!(read(doubtful), None, "{doubtful}");
    }
}

#[test]
fn each_application_has_its_own_date() {
    let mut machine = TestMachine::new();
    for name in ["Draw", "Notes"] {
        add_bundle(&machine, &format!("Applications/{name}.app"), "com.acme.a");
    }
    machine.answer_with(&LAST_USE, |files| {
        let is_draw = files[0].to_str().unwrap().ends_with("Draw.app");
        let answer = if is_draw {
            "2026-06-01 12:00:00 +0000"
        } else {
            "(null)"
        };
        Ok(answer.into())
    });
    let installed = machine.list(list);
    let find_date = |name| find(&installed.applications, name).last_used;
    assert_eq!(find_date("Draw"), Some(at_second(NOON)));
    assert_eq!(find_date("Notes"), None);
    assert_eq!(installed.unreadable, []);
}
