use crate::model::Weight;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Reason {
    #[error("it is running")]
    Running,
    #[error("it is paused")]
    Paused,
    #[error("it is restarting")]
    Restarting,
    #[error("the engine is already removing it")]
    BeingRemoved,
    #[error("it was never started, so it may be waiting for its first use")]
    NeverStarted,
    #[error("the engine could not remove it completely before, so what is left of it is not known")]
    HalfRemoved,
    #[error("the engine does not say whether it runs")]
    StateUnknown,
    #[error("it stopped less than {0} days ago")]
    StoppedRecently(u32),
    #[error("the engine does not say when it stopped")]
    ExitDateUnknown,
    #[error("its exit date is in the future, so its age is not known")]
    ExitDateInTheFuture,
    #[error("the engine does not say its time, so no age can be told")]
    EngineTimeUnknown,
    #[error("the engine does not say how large its own files are, and they would be lost")]
    OwnFilesUnknown,
    #[error("container '{name}' uses it and is {state}")]
    UsedByActiveContainer { name: String, state: &'static str },
    #[error("something other than the containers in this list uses it")]
    UsedByUnlisted,
    #[error("something uses it, maybe a container in this list whose uses are not all clear")]
    UsedByUnclear,
    #[error("containers use it and must go first: {0}")]
    UsedByContainers(String),
    #[error("it is not clear what some containers use, so its users may not all be known")]
    MayHaveOtherUsers,
    #[error("the engine does not say whether something uses it")]
    UseUnknown,
    #[error("the engine does not say whether something else uses it too")]
    OtherUseUnknown,
    #[error("it has a name, and pulling or building it again may not give the same content")]
    Named,
    #[error(
        "it is stored under a name by digest, so somebody may have asked for it by that digest. It can be downloaded again while the registry keeps it"
    )]
    StoredByDigest,
    #[error(
        "it has no tag, but the engine does not call it dangling, so something may be built on it"
    )]
    NotDangling,
    #[error("it may hold data that exists nowhere else")]
    MayHoldData,
    #[error("the engine does not say when it was created, so its removal would be refused")]
    CreationDateUnknown,
    #[error("it may have been made by hand, and its settings may be saved nowhere else")]
    SettingsWouldBeLost,
    #[error(
        "these records were used or made in the last {0} days or shortly before, or their age is not known, so the next builds may need them"
    )]
    CacheStillUseful(u32),
    #[error(
        "it also takes records without a date of last use that were made in the last {days} days, or whose age is not known: {count}"
    )]
    TakesAgelessRecords { days: u32, count: usize },
}

impl Reason {
    pub fn say_in_short(&self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Restarting => "restarting",
            Self::BeingRemoved => "being removed",
            Self::UsedByActiveContainer { .. }
            | Self::UsedByUnlisted
            | Self::UsedByContainers(_) => "in use",
            Self::UsedByUnclear | Self::MayHaveOtherUsers | Self::UseUnknown => "may be in use",
            _ => "not available",
        }
    }

    pub fn weigh(&self) -> Weight {
        match self {
            Self::HalfRemoved
            | Self::OwnFilesUnknown
            | Self::MayHoldData
            | Self::SettingsWouldBeLost => Weight::OnlyCopy,
            Self::Running
            | Self::Paused
            | Self::Restarting
            | Self::BeingRemoved
            | Self::UsedByActiveContainer { .. }
            | Self::UsedByUnlisted
            | Self::UsedByUnclear
            | Self::UsedByContainers(_)
            | Self::MayHaveOtherUsers
            | Self::UseUnknown
            | Self::OtherUseUnknown
            | Self::NeverStarted
            | Self::StateUnknown
            | Self::ExitDateUnknown
            | Self::ExitDateInTheFuture
            | Self::EngineTimeUnknown
            | Self::Named
            | Self::StoredByDigest
            | Self::NotDangling
            | Self::CreationDateUnknown => Weight::Lasting,
            Self::StoppedRecently(_)
            | Self::CacheStillUseful(_)
            | Self::TakesAgelessRecords { .. } => Weight::Passing,
        }
    }
}
