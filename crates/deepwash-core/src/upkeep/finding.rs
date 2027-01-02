use super::UpkeepTask;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    Needed(String),
    NotNeeded(String),
    Unknown(String),
    OnRequest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub task: &'static UpkeepTask,
    pub need: Need,
    pub details: Vec<String>,
}
