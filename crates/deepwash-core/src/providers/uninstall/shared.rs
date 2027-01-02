use super::LeftoverKind;
use super::neighbours::Neighbours;
use crate::applications::{Identifier, TraceKind};

const LIST_NOT_COMPLETE: &str =
    "the list of installed applications is not complete, so another one may use it";
const NOT_SEARCHED_ELSEWHERE: &str =
    "another copy of the application may stand outside the usual folders, and may use it";
const DEFAULT_OF_A_PACKAGER: &str =
    "its identifier is the one that a packaging program gives to every application";
const DEFAULT_IDENTIFIERS: [&str; 5] = [
    "com.electron.*",
    "com.example.*",
    "com.github.Electron",
    "com.tauri.dev",
    "org.pythonmac.unspecified.*",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Claim {
    Alone,
    Unclear(String),
    Refused(String),
}

impl Claim {
    pub fn find_objection(&self, kind: LeftoverKind) -> Option<&str> {
        match self {
            Self::Alone => None,
            Self::Unclear(_) if kind == LeftoverKind::Cache => None,
            Self::Unclear(why) | Self::Refused(why) => Some(why),
        }
    }

    pub fn refuse_every_doubt(self) -> Self {
        match self {
            Self::Unclear(why) => Self::Refused(why),
            claim => claim,
        }
    }
}

pub(super) struct WhatIsKnown {
    pub is_list_whole: bool,
    pub is_searched_elsewhere: bool,
}

pub(super) fn read_trace(identifier: &Identifier) -> Option<(TraceKind, &str)> {
    match identifier {
        Identifier::BundleId(text) => Some((TraceKind::BundleIdentifier, text)),
        Identifier::FlatpakId(text) => Some((TraceKind::FlatpakData, text)),
        Identifier::SnapName(text) => Some((TraceKind::SnapData, text)),
        Identifier::StoreFamily(text) => Some((TraceKind::StoreData, text)),
        Identifier::Package(_) | Identifier::ProductCode(_) | Identifier::RegistryKey(_) => None,
    }
}

pub(super) fn judge(
    trace: TraceKind,
    text: &str,
    neighbours: &Neighbours,
    known: &WhatIsKnown,
) -> Claim {
    if let Some(other) = neighbours.find_same(trace, text) {
        let name = &other.name;
        return Claim::Refused(format!(
            "'{name}' is installed too and has the same identifier"
        ));
    }
    let is_a_bundle = trace == TraceKind::BundleIdentifier;
    if is_a_bundle && is_a_default(text) {
        return Claim::Refused(DEFAULT_OF_A_PACKAGER.into());
    }
    if !known.is_list_whole {
        return Claim::Unclear(LIST_NOT_COMPLETE.into());
    }
    if is_a_bundle && !known.is_searched_elsewhere {
        return Claim::Unclear(NOT_SEARCHED_ELSEWHERE.into());
    }
    let related = neighbours.find_related(text).filter(|_| is_a_bundle);
    related.map_or(Claim::Alone, |other| {
        let name = &other.name;
        Claim::Unclear(format!(
            "'{name}' is installed too, and one of the two identifiers begins with the other"
        ))
    })
}

fn is_a_default(identifier: &str) -> bool {
    let identifier = identifier.to_lowercase();
    DEFAULT_IDENTIFIERS.iter().any(|known| {
        let known = known.to_lowercase();
        match known.strip_suffix('*') {
            Some(start) => identifier.starts_with(start),
            None => identifier == known,
        }
    })
}
