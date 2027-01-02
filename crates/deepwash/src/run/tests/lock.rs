use std::io::{self, ErrorKind};

use deepwash_core::run_lock::LockError;

use crate::exit::Exit;
use crate::run::lock::go_on_without_lock;

fn fail_with(kind: ErrorKind) -> LockError {
    LockError::NotLockable {
        file: "run.lock".into(),
        source: io::Error::from(kind),
    }
}

#[test]
fn a_full_disk_lets_a_run_without_journal_go_on_and_say_so() {
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        let problem = go_on_without_lock(&fail_with(kind), true).unwrap();
        assert!(problem.contains("run.lock"), "{problem}");
        assert!(problem.contains("another run"), "{problem}");
    }
}

#[test]
fn a_full_disk_without_the_option_names_the_option() {
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        let failure = go_on_without_lock(&fail_with(kind), false).unwrap_err();
        assert_eq!(failure.exit, Exit::Refused);
        assert!(failure.message.contains("--no-journal"));
    }
}

#[test]
fn every_other_problem_of_the_lock_stops_the_run() {
    let kinds = [
        ErrorKind::PermissionDenied,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::NotFound,
        ErrorKind::Unsupported,
    ];
    let errors = kinds.map(fail_with).into_iter();
    for error in errors.chain([LockError::AlreadyRunning]) {
        for may_go_without in [true, false] {
            let failure = go_on_without_lock(&error, may_go_without).unwrap_err();
            assert_eq!(failure.exit, Exit::Refused);
            assert_eq!(failure.message, error.to_string());
        }
    }
}
