use crate::model::WhyNotAvailable;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Objection {
    #[error("{0} runs from this file. Close it, then try again")]
    Running(String),
    #[error("the running programs could not be listed, so it may be running. Scan again")]
    ProgramsUnknown,
    #[error(
        "a launcher of your desktop or a link to your programs starts this file, so it is a program that you use"
    )]
    Integrated,
    #[error("whether a launcher of your desktop starts this file is not known: {0}")]
    LaunchersUnknown(String),
    #[error("it changed since it was shown. Scan again")]
    Changed,
    #[error("it is no longer an old installer in a download folder. Scan again")]
    NotOffered,
    #[error("the run was stopped before this could be checked")]
    Stopped,
    #[error("it changed, and no longer passes the size or the age that you asked for")]
    LeftOutByTheFilters,
}

impl Objection {
    pub fn describe(&self) -> WhyNotAvailable {
        let in_short = match self {
            Self::Running(_) => "running",
            Self::ProgramsUnknown => "may be running",
            Self::Integrated => "in use",
            Self::LaunchersUnknown(_) => "may be in use",
            Self::Changed | Self::NotOffered | Self::Stopped | Self::LeftOutByTheFilters => {
                "not available"
            }
        };
        WhyNotAvailable::new(self.to_string(), in_short)
    }
}
