use std::collections::HashSet;
use std::io;
use std::sync::{Mutex, PoisonError, RwLock};

use crate::platform::RunningPrograms;
use crate::scan::locking::lock;

static STARTS: RwLock<()> = RwLock::new(());
static PROBES: Mutex<Probes> = Mutex::new(Probes {
    running: Vec::new(),
    ended_while_watched: Vec::new(),
    watcher_count: 0,
});

struct Probes {
    running: Vec<u32>,
    ended_while_watched: Vec<u32>,
    watcher_count: usize,
}

pub(crate) fn read_other_programs() -> Option<RunningPrograms> {
    let watch = Watch::start();
    let mut programs = RunningPrograms::read()?;
    programs.leave_out_children(&watch.list_seen());
    Some(programs)
}

pub(super) fn start_known<T>(
    start: impl FnOnce() -> io::Result<T>,
    read_id: impl FnOnce(&T) -> u32,
) -> io::Result<T> {
    let _starting = STARTS.read().unwrap_or_else(PoisonError::into_inner);
    let started = start()?;
    lock(&PROBES).running.push(read_id(&started));
    Ok(started)
}

pub(super) fn forget(id: u32) {
    let mut probes = lock(&PROBES);
    probes.running.retain(|running| *running != id);
    if probes.watcher_count > 0 {
        probes.ended_while_watched.push(id);
    }
}

pub(super) struct Watch;

impl Watch {
    pub fn start() -> Self {
        lock(&PROBES).watcher_count += 1;
        Self
    }

    pub fn list_seen(&self) -> HashSet<u32> {
        let _nothing_starts = STARTS.write().unwrap_or_else(PoisonError::into_inner);
        let probes = lock(&PROBES);
        let ended = probes.ended_while_watched.iter();
        probes.running.iter().chain(ended).copied().collect()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut probes = lock(&PROBES);
        probes.watcher_count -= 1;
        if probes.watcher_count == 0 {
            probes.ended_while_watched.clear();
        }
    }
}
