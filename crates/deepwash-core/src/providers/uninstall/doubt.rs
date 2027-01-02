use crate::model::{Risk, Weight};
use crate::providers::folder_reasons::Reason;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum Doubt {
    #[error("an application goes only when you choose it")]
    OnlyWhenChosen,
    #[error("it is stopped only when its application goes")]
    StopsWithItsApplication,
    #[error("it needs the rights of the administrator")]
    NeedsAdministrator,
    #[error("it also uninstalls {}", name_all(.0))]
    TakesApplications(Vec<String>),
    #[error(
        "snap also deletes its data, for every account of this computer. It keeps a copy for about 30 days, unless automatic snapshots are off"
    )]
    LosesItsData,
    #[error("Windows also deletes its settings and its data, and keeps no copy")]
    LosesItsDataForGood,
    #[error("Deepwash does not know what its uninstaller deletes")]
    UnknownToDeepwash,
    #[error("it stays when its application goes, unless you choose it too")]
    IsLeftBehind,
    #[error("it holds settings, such as accounts and licences")]
    HoldsSettings,
    #[error("it may hold files that exist nowhere else")]
    MayBeUnique,
    #[error("its label is not the one of the application, so a person may have written it")]
    MaybeWrittenByHand,
    #[error("it belongs to {}, and goes only when all of them go", name_all(.0))]
    WaitsForAll(Vec<String>),
    #[error("{0}")]
    HasACaution(&'static str),
    #[error("a part of it cannot be read, so it would stay{ADVICE_ABOUT_PERMISSION}")]
    PartlyUnreadable,
}

const ADVICE_ABOUT_PERMISSION: &str = if cfg!(target_os = "macos") {
    ". It needs permission: allow Full Disk Access for this terminal in System Settings, Privacy & Security"
} else {
    ""
};

impl Doubt {
    pub fn find_risk(&self) -> Risk {
        match self {
            Self::TakesApplications(_)
            | Self::LosesItsData
            | Self::LosesItsDataForGood
            | Self::UnknownToDeepwash
            | Self::HoldsSettings
            | Self::MayBeUnique
            | Self::MaybeWrittenByHand
            | Self::HasACaution(_) => Risk::Data,
            Self::OnlyWhenChosen
            | Self::StopsWithItsApplication
            | Self::NeedsAdministrator
            | Self::IsLeftBehind
            | Self::WaitsForAll(_)
            | Self::PartlyUnreadable => Risk::Costly,
        }
    }
}

impl Reason for Doubt {
    fn weigh(&self) -> Weight {
        match self {
            Self::LosesItsData | Self::LosesItsDataForGood | Self::MayBeUnique => Weight::OnlyCopy,
            Self::OnlyWhenChosen
            | Self::StopsWithItsApplication
            | Self::NeedsAdministrator
            | Self::UnknownToDeepwash
            | Self::TakesApplications(_)
            | Self::IsLeftBehind
            | Self::HoldsSettings
            | Self::MaybeWrittenByHand
            | Self::WaitsForAll(_)
            | Self::HasACaution(_)
            | Self::PartlyUnreadable => Weight::Lasting,
        }
    }
}

fn name_all(applications: &[String]) -> String {
    let names = applications.iter().map(|name| format!("'{name}'"));
    names.collect::<Vec<_>>().join(", ")
}
