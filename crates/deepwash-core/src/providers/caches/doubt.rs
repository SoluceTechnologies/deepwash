use std::time::SystemTime;

use crate::model::{Risk, Weight};
use crate::providers::folder_reasons::{
    DoubtAboutContents, Reason, find_doubt_about_age, find_unreadable_part,
};
use crate::rules::Rule;
use crate::scan::Measured;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Doubt {
    #[error("{text}")]
    Caution { text: String, risk: Risk },
    #[error("{0} leads outside your home folder, so this may be more than a cache")]
    MovedOutside(String),
    #[error("{0} leads into the folder around it, so settings or data may be there")]
    SharedWith(&'static str),
    #[error("the running programs could not be listed, so a program may be using it")]
    ProgramsUnknown,
    #[error("a part of it could not be read, so it may hold more than a cache")]
    PartlyUnreadable,
    #[error("it holds no file, so its age is not known")]
    AgeUnknown,
    #[error("it changed in the last {0} days")]
    Recent(u32),
    #[error("it needs the rights of the administrator")]
    NeedsAdministrator,
    #[error("{0} decides what goes, and Deepwash cannot list it before")]
    ProgramDecides(&'static str),
}

impl From<DoubtAboutContents> for Doubt {
    fn from(doubt: DoubtAboutContents) -> Self {
        match doubt {
            DoubtAboutContents::PartlyUnreadable => Self::PartlyUnreadable,
            DoubtAboutContents::AgeUnknown => Self::AgeUnknown,
            DoubtAboutContents::Recent(days) => Self::Recent(days),
        }
    }
}

impl Reason for Doubt {
    fn weigh(&self) -> Weight {
        match self {
            Self::PartlyUnreadable
            | Self::Caution {
                risk: Risk::Data, ..
            } => Weight::OnlyCopy,
            Self::Caution { .. }
            | Self::MovedOutside(_)
            | Self::SharedWith(_)
            | Self::NeedsAdministrator
            | Self::ProgramDecides(_) => Weight::Lasting,
            Self::ProgramsUnknown | Self::AgeUnknown | Self::Recent(_) => Weight::Passing,
        }
    }
}

pub fn find_caution(rule: &Rule) -> Option<Doubt> {
    if rule.risk == Risk::Safe {
        return None;
    }
    Some(Doubt::Caution {
        text: rule.caution.clone().unwrap_or_default(),
        risk: rule.risk,
    })
}

pub fn list_doubts_from_contents(
    measured: &Measured,
    now: SystemTime,
    min_age_days: u32,
) -> Vec<Doubt> {
    let from_age = (min_age_days > 0)
        .then(|| find_doubt_about_age(measured, now, min_age_days))
        .flatten();
    let found = find_unreadable_part(measured).into_iter().chain(from_age);
    found.map(Doubt::from).collect()
}
