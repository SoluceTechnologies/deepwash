use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::config::Loaded;
use crate::exec::{EngineOps, OwnerTools};
use crate::journal::{Journal, Outcome};
use crate::model::{CancelToken, Size, Tool};
use crate::platform::Dirs;
use crate::safety::Guard;

pub struct ApplyContext<'run, 'lock> {
    pub dirs: &'run Dirs,
    pub loaded: &'run Loaded,
    pub guards: Vec<(Tool, Arc<dyn Guard>)>,
    pub journal: &'run mut Journal<'lock>,
    pub goes_on_without_journal: bool,
    pub cancel: &'run CancelToken,
    pub engine: Option<&'run dyn EngineOps>,
    pub owner_tools: &'run OwnerTools,
    pub events: Sender<ApplyEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyEvent {
    GateOpened,
    Started(String),
    Finished {
        id: String,
        outcome: Outcome,
        freed: Size,
    },
}
