use sysinfo::{MemoryRefreshKind, System};

use super::snapshot::{Memory, Missing, Part};

pub(super) fn read_memory(system: &mut System, missing: &mut Vec<Missing>) -> Memory {
    system.refresh_memory_specifics(MemoryRefreshKind::everything());
    let tell = |amount: u64| Some(amount).filter(|amount| *amount > 0);
    let Some(total) = tell(system.total_memory()) else {
        let why = "The size of the memory cannot be read";
        missing.push(Missing::new(Part::Memory, why));
        return Memory::default();
    };
    let memory = Memory {
        total: Some(total),
        used: tell(system.used_memory()),
        available: tell(system.available_memory()),
        swap_total: Some(system.total_swap()),
        swap_used: (!cfg!(windows)).then(|| system.used_swap()),
    };
    if memory.used.is_none() || memory.available.is_none() {
        let why = "The system does not tell how much memory is used";
        missing.push(Missing::new(Part::Memory, why));
    }
    if memory.swap_used.is_none() {
        let why = "Deepwash cannot read how much of the page file is used";
        missing.push(Missing::new(Part::Swap, why));
    }
    memory
}
