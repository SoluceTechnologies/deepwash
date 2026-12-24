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
    #[error("the engine does not say how large its own files are, and they would be lost")]
    OwnFilesUnknown,
    #[error("container '{0}' uses it and is not stopped")]
    UsedByActiveContainer(String),
    #[error("something that is not in this list uses it")]
    UsedByUnlisted,
    #[error("containers use it and must go first: {0}")]
    UsedByContainers(String),
    #[error("some containers do not say what they use, so another one may use it too")]
    MayHaveOtherUsers,
    #[error("the engine does not say whether something uses it")]
    UseUnknown,
    #[error("it has a name, and pulling or building it again may not give the same content")]
    Named,
    #[error(
        "it has no name, but the engine does not call it unused, so it may have been pulled by its digest"
    )]
    NotDangling,
    #[error("it may hold data that exists nowhere else")]
    MayHoldData,
    #[error("the engine does not say when it was created, so its removal would be refused")]
    CreationDateUnknown,
    #[error("it may have been made by hand, and its settings are saved nowhere else")]
    SettingsWouldBeLost,
    #[error(
        "it was used in the last {0} days or its age is not certain, so the next builds may need it"
    )]
    CacheStillUseful(u32),
    #[error("the age of some records is not certain, and the engine would also remove them: {0}")]
    HoldsAgelessRecords(usize),
}
