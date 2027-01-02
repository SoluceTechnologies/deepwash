use std::collections::HashSet;
use std::io;
use std::sync::{Mutex, PoisonError, RwLock};

use crate::platform::RunningPrograms;
use crate::scan::locking::lock;

pub(in crate::exec) static OWN_PROGRAMS: OwnPrograms = OwnPrograms::new();

pub(in crate::exec) struct OwnPrograms {
    starts: RwLock<()>,
    probes: Mutex<Probes>,
}

struct Probes {
    running: Vec<u32>,
    ended_while_watched: Vec<u32>,
    watcher_count: usize,
}

pub(crate) fn read_other_programs() -> Option<RunningPrograms> {
    let watch = OWN_PROGRAMS.watch();
    let mut programs = RunningPrograms::read()?;
    programs.leave_out_children(&watch.list_seen());
    Some(programs)
}

impl OwnPrograms {
    pub const fn new() -> Self {
        Self {
            starts: RwLock::new(()),
            probes: Mutex::new(Probes {
                running: Vec::new(),
                ended_while_watched: Vec::new(),
                watcher_count: 0,
            }),
        }
    }

    pub fn start<T>(
        &self,
        start: impl FnOnce() -> io::Result<T>,
        read_id: impl FnOnce(&T) -> u32,
    ) -> io::Result<T> {
        let _starting = self.starts.read().unwrap_or_else(PoisonError::into_inner);
        let started = start()?;
        lock(&self.probes).running.push(read_id(&started));
        Ok(started)
    }

    pub fn forget(&self, id: u32) {
        let mut probes = lock(&self.probes);
        probes.running.retain(|running| *running != id);
        if probes.watcher_count > 0 {
            probes.ended_while_watched.push(id);
        }
    }

    pub(super) fn watch(&self) -> Watch<'_> {
        lock(&self.probes).watcher_count += 1;
        Watch(self)
    }
}

pub(super) struct Watch<'programs>(&'programs OwnPrograms);

impl Watch<'_> {
    pub fn list_seen(&self) -> HashSet<u32> {
        let _nothing_starts = self
            .0
            .starts
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let probes = lock(&self.0.probes);
        let ended = probes.ended_while_watched.iter();
        probes.running.iter().chain(ended).copied().collect()
    }
}

impl Drop for Watch<'_> {
    fn drop(&mut self) {
        let mut probes = lock(&self.0.probes);
        probes.watcher_count -= 1;
        if probes.watcher_count == 0 {
            probes.ended_while_watched.clear();
        }
    }
}
