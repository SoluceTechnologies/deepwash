use std::panic::{AssertUnwindSafe, catch_unwind};

use super::live_terminal::{LiveTerminal, PURGE_THAT_TELLS_ITS_NUMBER, Settings, wait_until_gone};
use crate::support::MadeUpHome;

const IGNORES_ITS_END: &str = "trap '' HUP TERM; ";

#[test]
fn a_failed_test_leaves_no_program_behind() {
    let home = MadeUpHome::new();
    let command = format!("{IGNORES_ITS_END}{PURGE_THAT_TELLS_ITS_NUMBER}");
    let Some(terminal) = LiveTerminal::open(&home, &command) else {
        return;
    };
    terminal.wait_for("0 items selected");
    let number = terminal.read_number();
    let failure = catch_unwind(AssertUnwindSafe(move || {
        let _ends_when_dropped = terminal;
        panic!("asked by a test");
    }));
    assert!(failure.is_err());
    wait_until_gone(&number);
}

#[test]
fn a_program_that_nobody_ends_has_a_longest_life() {
    let home = MadeUpHome::new();
    let settings = Settings {
        longest_life_in_seconds: 3,
        ..Settings::default()
    };
    let command = format!("{IGNORES_ITS_END}{PURGE_THAT_TELLS_ITS_NUMBER}");
    let Some(terminal) = LiveTerminal::open_with(&home, &command, &settings) else {
        return;
    };
    terminal.wait_for("0 items selected");
    wait_until_gone(&terminal.read_number());
}

#[test]
fn ending_one_terminal_leaves_an_earlier_one_of_the_same_home_alone() {
    let home = MadeUpHome::new();
    let Some(mut first) = LiveTerminal::open(&home, PURGE_THAT_TELLS_ITS_NUMBER) else {
        return;
    };
    first.wait_for("0 items selected");
    drop(LiveTerminal::open(&home, PURGE_THAT_TELLS_ITS_NUMBER));
    assert!(first.signal("0"));
    first.type_text("q");
    assert_eq!(first.end().code, 0);
}

#[test]
fn a_program_that_ignores_its_lost_terminal_is_ended_too() {
    let home = MadeUpHome::new();
    let command =
        format!("{IGNORES_ITS_END}echo $$ > \"$PID_FILE\"; echo READY; while :; do sleep 1; done");
    let Some(terminal) = LiveTerminal::open(&home, &command) else {
        return;
    };
    terminal.wait_for("READY");
    let number = terminal.read_number();
    drop(terminal);
    wait_until_gone(&number);
}
