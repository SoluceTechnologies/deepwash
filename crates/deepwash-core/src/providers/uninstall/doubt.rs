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
}

impl Doubt {
    pub fn find_risk(&self) -> Risk {
        match self {
            Self::TakesApplications(_)
            | Self::LosesItsData
            | Self::LosesItsDataForGood
            | Self::UnknownToDeepwash => Risk::Data,
            Self::OnlyWhenChosen | Self::StopsWithItsApplication | Self::NeedsAdministrator => {
                Risk::Costly
            }
        }
    }
}

impl Reason for Doubt {
    fn weigh(&self) -> Weight {
        match self {
            Self::LosesItsData | Self::LosesItsDataForGood => Weight::OnlyCopy,
            Self::OnlyWhenChosen
            | Self::StopsWithItsApplication
            | Self::NeedsAdministrator
            | Self::UnknownToDeepwash
            | Self::TakesApplications(_) => Weight::Lasting,
        }
    }
}

fn name_all(applications: &[String]) -> String {
    let names = applications.iter().map(|name| format!("'{name}'"));
    names.collect::<Vec<_>>().join(", ")
}
