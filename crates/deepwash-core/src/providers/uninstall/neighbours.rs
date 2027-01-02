use super::shared::read_trace;
use crate::applications::{Application, Identifier, TraceKind};

pub(super) struct Neighbours<'a>(Vec<&'a Application>);

impl<'a> Neighbours<'a> {
    pub fn of_nobody(entries: impl Iterator<Item = &'a Application>) -> Self {
        Self(entries.collect())
    }

    pub fn of(application: &Application, entries: impl Iterator<Item = &'a Application>) -> Self {
        let mut own_entry_is_left_out = false;
        let is_another = |found: &&Application| {
            let is_in_the_same_bundle = found.place.is_some() && found.place == application.place;
            let is_own_entry = !own_entry_is_left_out && *found == application;
            own_entry_is_left_out |= is_own_entry;
            !is_in_the_same_bundle && !is_own_entry
        };
        Self(entries.filter(is_another).collect())
    }

    pub fn find_same(&self, trace: TraceKind, text: &str) -> Option<&'a Application> {
        self.find(|other| {
            let mut identifiers = other.identifiers.iter().filter_map(read_trace);
            let has_it =
                identifiers.any(|found| found.0 == trace && found.1.eq_ignore_ascii_case(text));
            let is_its_name = trace == TraceKind::BundleIdentifier
                && list_names(other).any(|name| name.eq_ignore_ascii_case(text));
            has_it || is_its_name
        })
    }

    pub fn find_related(&self, text: &str) -> Option<&'a Application> {
        self.find(|other| {
            list_bundle_identifiers(other)
                .any(|identifier| is_below(text, identifier) || is_below(identifier, text))
        })
    }

    pub fn find_part_of(&self, trace: TraceKind, text: &str) -> Option<&'a Application> {
        self.find(|other| {
            let mut identifiers = other.identifiers.iter().filter_map(read_trace);
            identifiers.any(|found| found.0 == trace && holds_parts(text, found.1))
        })
    }

    pub fn find_owner_of_agent(&self, names: [&str; 2]) -> Option<&'a Application> {
        self.find(|other| names.into_iter().any(|name| bears_identifier(other, name)))
    }

    fn find(&self, is_wanted: impl Fn(&Application) -> bool) -> Option<&'a Application> {
        self.0.iter().copied().find(|other| is_wanted(other))
    }
}

pub(super) fn bears_identifier(application: &Application, name: &str) -> bool {
    list_bundle_identifiers(application)
        .any(|identifier| name.eq_ignore_ascii_case(identifier) || is_below(name, identifier))
}

pub(super) fn holds_parts(text: &str, wanted: &str) -> bool {
    let text: Vec<&str> = text.split('.').collect();
    let wanted: Vec<&str> = wanted.split('.').collect();
    text.windows(wanted.len()).any(|parts| {
        let mut pairs = parts.iter().zip(&wanted);
        pairs.all(|(part, wanted)| part.eq_ignore_ascii_case(wanted))
    })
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
