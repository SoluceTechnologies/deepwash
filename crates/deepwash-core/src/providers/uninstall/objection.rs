use super::advice::Advice;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum Objection {
    #[error("Deepwash still looks at it")]
    StillLookedAt,
    #[error("{0}")]
    PartOfTheSystem(&'static str),
    #[error("{0}")]
    Locked(&'static str),
    #[error(
        "it belongs to another account, such as the administrator. To remove it yourself, move it to the Trash in the Finder, which asks for the rights"
    )]
    BundleOfAnotherAccount,
    #[error(
        "{0}. To remove it yourself, open the settings of Windows, then 'Apps' and 'Installed apps'"
    )]
    NoUninstaller(String),
    #[error("{0}")]
    Stays(String),
    #[error("{0}")]
    NothingCanBeTold(String),
    #[error(
        "{program} was not found in the folders of the system, or others may change it{advice}"
    )]
    NoProgram {
        program: &'static str,
        advice: Advice,
    },
    #[error(
        "Homebrew follows the instructions of the cask, which may delete folders, stop services and run scripts. Nobody can list them before{0}"
    )]
    InstructionsOfACask(Advice),
    #[error(
        "the Flatpak installation that holds it is not the usual one, so the command could reach another copy"
    )]
    AnotherInstallation,
    #[error("what would go is not known: {0}")]
    Unknown(String),
    #[error("'{name}' would go too, which must stay: {reason}")]
    TakesWhatMustStay { name: String, reason: &'static str },
    #[error("it holds a file of a folder that must stay: {0}")]
    Kept(String),
    #[error("{0}")]
    CannotRun(String),
    #[error("{0} is running. Close it first, then try again")]
    Running(String),
    #[error(
        "{program} is running as a service. Stop it first, with 'sudo systemctl stop {unit}', then try again"
    )]
    ServiceIsRunning { program: String, unit: String },
    #[error(
        "{0} is running. Close it first, also in the menu bar. When it comes back by itself, turn it off in the settings of macOS, under 'General' and 'Login Items'. Then try again"
    )]
    BundleIsRunning(String),
    #[error(
        "its background service {0} did not end, so it stays. Turn it off in the settings of macOS, under 'General' and 'Login Items', then try again"
    )]
    ServiceStillRuns(String),
    #[error(
        "it holds '{0}', so a part of it works outside of its bundle. Use its own uninstaller, or move it to the Trash in the Finder, which tells macOS"
    )]
    WorksOutside(&'static str),
    #[error("the running programs could not be listed, so it may be open. Try again")]
    ProgramsUnknown,
    #[error("'{0}' is still installed, so what belongs to it stays")]
    ApplicationStillThere(String),
    #[error(
        "nothing shows that everything with its identifier is unchanged for 30 days, so its application may only be between two versions"
    )]
    PerhapsRecent,
    #[error("it is not installed any more")]
    NotInstalled,
    #[error("the packages that would go are no longer the ones that were shown. Scan again")]
    Changed,
    #[error("it is no longer what was shown, maybe after an update. Scan again")]
    Updated,
    #[error("the run was stopped before this could be checked")]
    Stopped,
}

impl Objection {
    pub fn say_in_short(&self) -> &'static str {
        match self {
            Self::PartOfTheSystem(_) => "needed by the system",
            Self::BundleOfAnotherAccount | Self::WorksOutside(_) => "use the Finder",
            Self::NoUninstaller(_) => "use the settings",
            Self::InstructionsOfACask(_) => "use brew",
            Self::TakesWhatMustStay { .. } => "takes what must stay",
            Self::Stays(_) | Self::Kept(_) => "holds what must stay",
            Self::Running(_)
            | Self::ServiceIsRunning { .. }
            | Self::BundleIsRunning(_)
            | Self::ServiceStillRuns(_) => "running",
            Self::NoProgram { .. } | Self::CannotRun(_) => "only by hand",
            Self::NothingCanBeTold(_) | Self::Unknown(_) | Self::ProgramsUnknown => "not clear",
            Self::PerhapsRecent => "maybe recent",
            Self::StillLookedAt
            | Self::Locked(_)
            | Self::AnotherInstallation
            | Self::ApplicationStillThere(_)
            | Self::NotInstalled
            | Self::Changed
            | Self::Updated
            | Self::Stopped => "not available",
        }
    }
}
