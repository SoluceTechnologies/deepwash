use std::fs::File;
use std::io::{IsTerminal, Write};
use std::thread;
use std::time::{Duration, Instant};

use rustix::fs::{Mode, OFlags, open};
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

use super::is_hung_up;

const LONGEST_START_OF_A_CHILD: Duration = Duration::from_secs(5);

#[test]
fn a_terminal_whose_other_side_is_closed_is_hung_up() {
    let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY;
    let other_side = openpt(flags).unwrap();
    fcntl_setfd(&other_side, FdFlags::CLOEXEC).unwrap();
    grantpt(&other_side).unwrap();
    unlockpt(&other_side).unwrap();
    let name = ptsname(&other_side, Vec::new()).unwrap();
    let flags = OFlags::RDWR | OFlags::NOCTTY;
    let terminal = File::from(open(name, flags, Mode::empty()).unwrap());
    assert!(terminal.is_terminal() && !is_hung_up(&terminal));
    let mut other_side = File::from(other_side);
    other_side.write_all(b"typed\n").unwrap();
    assert!(!is_hung_up(&terminal));
    drop(other_side);
    let start = Instant::now();
    while !is_hung_up(&terminal) && start.elapsed() < LONGEST_START_OF_A_CHILD {
        thread::yield_now();
    }
    let still_calls_itself_a_terminal = terminal.is_terminal();
    assert!(is_hung_up(&terminal), "{still_calls_itself_a_terminal}");
}

#[test]
fn a_plain_file_never_hangs_up() {
    assert!(!is_hung_up(&tempfile::tempfile().unwrap()));
}
