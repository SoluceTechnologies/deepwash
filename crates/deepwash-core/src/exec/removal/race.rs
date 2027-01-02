use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    OpeningItem,
    EnteringSubfolder,
    LeavingSubfolder,
    RemovingItem,
    #[cfg(target_os = "linux")]
    WritingNote,
    #[cfg(target_os = "linux")]
    ComparingAgain,
    #[cfg(target_os = "linux")]
    GivingBack,
    #[cfg(target_os = "linux")]
    LookingAtWhatArrived,
    #[cfg(target_os = "linux")]
    CheckingNote,
    #[cfg(target_os = "linux")]
    RemovingNote,
    #[cfg(unix)]
    MovingToTrash,
}

struct Interference {
    change: Box<dyn FnMut(Step)>,
    reached: Vec<Step>,
}

thread_local! {
    static INTERFERENCE: RefCell<Option<Interference>> = const { RefCell::new(None) };
}

pub fn reach(step: Step) {
    INTERFERENCE.with_borrow_mut(|interference| {
        if let Some(interference) = interference {
            interference.reached.push(step);
            (interference.change)(step);
        }
    });
}

pub fn interfere<Outcome>(
    change: impl FnMut(Step) + 'static,
    run: impl FnOnce() -> Outcome,
) -> (Outcome, Vec<Step>) {
    INTERFERENCE.set(Some(Interference {
        change: Box::new(change),
        reached: Vec::new(),
    }));
    let outcome = run();
    let interference = INTERFERENCE.take();
    (
        outcome,
        interference.map_or(Vec::new(), |past| past.reached),
    )
}
