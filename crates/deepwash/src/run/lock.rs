use std::io::ErrorKind;

use deepwash_core::platform::Dirs;
use deepwash_core::run_lock::{LockError, RunLock, lock};

use crate::exit::Failure;

pub struct TakenLock {
    pub held: Option<RunLock>,
    pub problem: Option<String>,
}

pub fn take_lock(dirs: &Dirs, may_go_without: bool) -> Result<TakenLock, Failure> {
    match lock(dirs) {
        Ok(held) => Ok(TakenLock {
            held: Some(held),
            problem: None,
        }),
        Err(error) => go_on_without_lock(&error, may_go_without).map(|problem| TakenLock {
            held: None,
            problem: Some(problem),
        }),
    }
}

pub fn go_on_without_lock(error: &LockError, may_go_without: bool) -> Result<String, Failure> {
    if !is_disk_full(error) {
        return Err(Failure::refused(error));
    }
    if !may_go_without {
        return Err(Failure::refused(format!(
            "{error}. To remove all the same, without writing what was removed, add --no-journal"
        )));
    }
    Ok(format!(
        "{error}. This run goes on without it, so another run at the same time would not be noticed"
    ))
}

fn is_disk_full(error: &LockError) -> bool {
    let LockError::NotLockable { source, .. } = error else {
        return false;
    };
    matches!(
        source.kind(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded
    )
}
