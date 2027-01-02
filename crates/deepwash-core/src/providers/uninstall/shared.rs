use super::LeftoverKind;
use crate::applications::{Application, Identifier, Installed, TraceKind};

const LIST_NOT_COMPLETE: &str =
    "the list of installed applications is not complete, so another one may use it";
const NAME_OF_THE_MAKER: &str =
    "it may be the folder of the company, whose other programs may use it too";
const NAME_WITH_SEVERAL_SPELLINGS: &str = "its letters can be written in several ways, so the name of another application may be the same";
const NAME_LIKE_AN_IDENTIFIER: &str =
    "the application calls itself by what may be the identifier of another one";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Claim {
    Alone,
    Unclear(String),
    Shared(String),
}

impl Claim {
    pub fn find_objection(&self, kind: LeftoverKind) -> Option<&str> {
        match self {
            Self::Alone => None,
            Self::Unclear(_) if kind == LeftoverKind::Cache => None,
            Self::Unclear(why) | Self::Shared(why) => Some(why),
        }
    }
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

pub(super) struct Neighbours<'a> {
    application: &'a Application,
    others: Vec<&'a Application>,
    installed: &'a Installed,
}

impl<'a> Neighbours<'a> {
    pub fn of(application: &'a Application, installed: &'a Installed) -> Self {
        let mut own_entry_is_left_out = false;
        let is_another = |found: &&Application| {
            let is_in_the_same_bundle = found.place.is_some() && found.place == application.place;
            let is_own_entry = !own_entry_is_left_out && *found == application;
            own_entry_is_left_out |= is_own_entry;
            !is_in_the_same_bundle && !is_own_entry
        };
        let all = installed.applications.iter().chain(&installed.others);
        Self {
            application,
            others: all.filter(is_another).collect(),
            installed,
        }
    }

    pub fn judge_identifier(&self, trace: TraceKind, text: &str) -> Claim {
        let mut others = self.others.iter();
        if let Some(other) = others.find(|other| claims(other, trace, text)) {
            let name = &other.name;
            return Claim::Shared(format!(
                "'{name}' is installed too and has the same identifier"
            ));
        }
        if !self.installed.can_tell_what_is_gone(trace) {
            return Claim::Unclear(LIST_NOT_COMPLETE.into());
        }
        let mut others = self.others.iter();
        let related = others.find(|other| is_related(other, trace, text));
        related.map_or(Claim::Alone, |other| {
            let name = &other.name;
            Claim::Unclear(format!(
                "'{name}' is installed too, and one of the two identifiers begins with the other"
            ))
        })
    }

    pub fn judge_name(&self, name: &str) -> Claim {
        if name.contains('.') {
            return Claim::Shared(NAME_LIKE_AN_IDENTIFIER.into());
        }
        if !name.is_ascii() {
            return Claim::Shared(NAME_WITH_SEVERAL_SPELLINGS.into());
        }
        let wanted = keep_letters(name);
        let mut others = self.others.iter();
        let other = others.find(|other| {
            let mut texts = list_texts(other).into_iter();
            texts.any(|text| keep_letters(text).starts_with(&wanted))
        });
        if let Some(other) = other {
            let other = &other.name;
            return Claim::Shared(format!(
                "'{other}' is installed too, and may use a folder of this name"
            ));
        }
        if self.is_name_of_the_maker(&wanted) {
            return Claim::Shared(NAME_OF_THE_MAKER.into());
        }
        Claim::Alone
    }

    pub fn find_owner_of_agent(&self, names: &[&str]) -> Option<&Application> {
        let mut others = self.others.iter();
        let owner = others.find(|other| {
            list_bundle_identifiers(other).any(|identifier| {
                let mut names = names.iter();
                names
                    .any(|name| name.eq_ignore_ascii_case(identifier) || is_below(name, identifier))
            })
        });
        owner.copied()
    }

    fn is_name_of_the_maker(&self, wanted: &str) -> bool {
        list_bundle_identifiers(self.application).any(|identifier| {
            let before_the_last = identifier.rsplit_once('.').map_or("", |(start, _)| start);
            let mut parts = before_the_last.split('.');
            parts.any(|part| keep_letters(part) == wanted)
        })
    }
}

fn claims(other: &Application, trace: TraceKind, text: &str) -> bool {
    let mut identifiers = other.identifiers.iter().filter_map(read_trace);
    let has_it = identifiers
        .any(|(found_trace, found)| found_trace == trace && found.eq_ignore_ascii_case(text));
    let is_its_name = trace == TraceKind::BundleIdentifier
        && list_names(other).any(|name| name.eq_ignore_ascii_case(text));
    has_it || is_its_name
}

fn is_related(other: &Application, trace: TraceKind, text: &str) -> bool {
    trace == TraceKind::BundleIdentifier
        && list_bundle_identifiers(other)
            .any(|identifier| is_below(text, identifier) || is_below(identifier, text))
}

fn is_below(text: &str, identifier: &str) -> bool {
    let text = text.as_bytes();
    let identifier = identifier.as_bytes();
    text.get(identifier.len()) == Some(&b'.')
        && text[..identifier.len()].eq_ignore_ascii_case(identifier)
}

fn list_bundle_identifiers(application: &Application) -> impl Iterator<Item = &str> {
    let identifiers = application.identifiers.iter();
    identifiers.filter_map(|identifier| match identifier {
        Identifier::BundleId(text) => Some(text.as_str()),
        _ => None,
    })
}

fn list_names(application: &Application) -> impl Iterator<Item = &str> {
    let in_information = application.name_in_information.as_deref();
    [application.name.as_str()]
        .into_iter()
        .chain(in_information)
}

fn list_texts(application: &Application) -> Vec<&str> {
    let identifiers = application.identifiers.iter().filter_map(|identifier| {
        let package = match identifier {
            Identifier::Package(text) => Some(text.as_str()),
            _ => None,
        };
        package.or_else(|| read_trace(identifier).map(|(_, text)| text))
    });
    let parts = identifiers.flat_map(|text| text.split('.').chain([text]));
    list_names(application).chain(parts).collect()
}

fn keep_letters(text: &str) -> String {
    let letters = text.chars().filter(|letter| letter.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}
