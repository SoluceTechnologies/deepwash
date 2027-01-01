use std::time::SystemTime;

use crate::model::{Risk, Size, Weight, WhyNotTicked};
use crate::rules::Rule;
use crate::scan::Measured;
use crate::units::has_reached_age;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Doubt {
    #[error("{text}")]
    Caution { text: String, risk: Risk },
    #[error("the running programs could not be listed, so a program may be using it")]
    ProgramsUnknown,
    #[error("a part of it could not be read, so it may hold more than a cache")]
    PartlyUnreadable,
    #[error("it holds no file, so its age is not known")]
    AgeUnknown,
    #[error("it changed in the last {0} days")]
    Recent(u32),
}

impl Doubt {
    pub fn weigh(&self) -> Weight {
        match self {
            Self::PartlyUnreadable
            | Self::Caution {
                risk: Risk::Data, ..
            } => Weight::OnlyCopy,
            Self::Caution { .. } => Weight::Lasting,
            Self::ProgramsUnknown | Self::AgeUnknown | Self::Recent(_) => Weight::Passing,
        }
    }
}

pub fn describe_doubts(doubts: &[Doubt]) -> Vec<WhyNotTicked> {
    let doubts = doubts.iter();
    doubts
        .map(|doubt| WhyNotTicked::new(doubt.to_string(), doubt.weigh()))
        .collect()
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
    let is_partial = matches!(measured.size, Size::AtLeast(_) | Size::Unknown);
    let from_age = match measured.newest {
        _ if min_age_days == 0 => None,
        None => Some(Doubt::AgeUnknown),
        Some(newest) if !has_reached_age(newest, now, min_age_days) => {
            Some(Doubt::Recent(min_age_days))
        }
        Some(_) => None,
    };
    let from_reading = is_partial.then_some(Doubt::PartlyUnreadable);
    from_reading.into_iter().chain(from_age).collect()
}
