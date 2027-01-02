use std::path::Path;

use super::entries::{is_fingerprint, is_plain_name};
use super::removal_answers::read_removal;
use super::row::{OwnerRow, Reading, RemovalForm};
use crate::applications::{
    RegistryKey, Source, is_package_name, is_product_code, is_service_label, is_store_package,
};
use crate::model::OwnerCommand;
use crate::sanitize::clean_text;

const COLUMNS_OF_SNAPS: [&str; 6] = ["Name", "Version", "Rev", "Tracking", "Publisher", "Notes"];
const NOT_ACTIVE: &str = "disabled";
const MARK_OF_A_LOCAL_REVISION: char = 'x';
const LONGEST_SNAP_NAME: usize = 51;
const MOST_DIGITS: usize = 9;
const NO_PACKAGES: &str = "==> no candidate packages found for pruning";
const TITLE_OF_PACKAGES: &str = "==> Candidate packages:";
const START_OF_THE_COUNT: &str = "==> finished dry run: ";
const END_OF_THE_COUNT: &str = " candidates (";
const MARK_OF_A_PACKAGE: &str = ".pkg.tar";
const END_OF_A_SIGNATURE: &str = ".sig";

pub(super) const SESSION_OF_A_PERSON: &str = "gui";
const MARK_OF_AN_ARCHITECTURE: char = ':';
const START_OF_A_MARK: char = '{';

const ANOTHER_FORM: &str = "its answer has another form than expected";
const NOTHING_IN_USE: &str =
    "no revision of this program is in use, so this one may hold its only data";
const NEWER: &str = "it is newer than the one in use, so its data may be newer too";
const FROM_A_FILE: &str =
    "it was installed from a file, or the one in use was, so nothing tells which is older";
const CUT: &str = "its answer is empty or was cut";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Going {
    pub values: Vec<String>,
    pub compared: String,
    pub told: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Answer {
    pub going: Vec<Going>,
    pub left_alone: Vec<String>,
}

pub(super) fn read_answer(
    reading: Reading,
    answer: &[u8],
    wanted: &str,
) -> Result<Answer, &'static str> {
    let text = str::from_utf8(answer).map_err(|_| "its answer is not valid text")?;
    let is_checked_by_its_form = reading == Reading::Removal(RemovalForm::Dnf);
    if !text.ends_with('\n') && !is_checked_by_its_form {
        return Err(CUT);
    }
    match reading {
        Reading::OldPackages => read_old_packages(text).map(Answer::of),
        Reading::OldSnapRevisions => read_old_snap_revisions(text),
        Reading::EntriesOfTheAdministrator => Err(ANOTHER_FORM),
        Reading::Removal(form) => read_removal(form, text, wanted).map(Answer::of),
    }
}

impl Answer {
    pub fn of(going: Vec<Going>) -> Self {
        Self {
            going,
            left_alone: Vec::new(),
        }
    }
}

pub(super) fn accepts_values(row: &OwnerRow, values: &[String]) -> bool {
    if row.command == OwnerCommand::MsiRemove {
        return matches!(values, [key, product] if is_product_code(product)
            && RegistryKey::read(key).is_some_and(|key| key.name == *product));
    }
    if let Some(source) = row.command.find_source() {
        return names_what_goes(source, values);
    }
    match (
        row.question.as_ref().map(|question| question.reading),
        values,
    ) {
        (Some(Reading::OldSnapRevisions), [name, revision]) => {
            is_snap_name(name) && read_revision(revision).is_some()
        }
        (Some(Reading::EntriesOfTheAdministrator), [name, fingerprint]) => {
            is_plain_name(name) && is_fingerprint(fingerprint)
        }
        (Some(Reading::OldSnapRevisions | Reading::EntriesOfTheAdministrator), _) => false,
        (Some(Reading::OldPackages) | None, values) => values.is_empty(),
        (Some(Reading::Removal(_)), _) => false,
    }
}

fn is_service_of_a_person(service: &str) -> bool {
    let parts: Vec<&str> = service.split('/').collect();
    matches!(parts[..], [SESSION_OF_A_PERSON, account, label]
        if account.parse::<u32>().is_ok() && is_service_label(label))
}

fn names_what_goes(source: Source, values: &[String]) -> bool {
    let is_name = |name: &String| is_package_name(source, name);
    match (source, values) {
        (Source::Flatpak { user: true }, [reference, folder]) => {
            let is_written_plainly =
                clean_text(folder.as_ref()) == *folder && !folder.contains(START_OF_A_MARK);
            is_name(reference) && Path::new(folder).is_absolute() && is_written_plainly
        }
        (Source::Flatpak { user: false }, [reference]) => is_name(reference),
        (Source::Snap, [snap]) => is_snap_name(snap),
        (Source::Bundle, [service]) => is_service_of_a_person(service),
        (Source::Registered, [key]) => RegistryKey::read(key).is_some(),
        (Source::Store, [package]) => is_store_package(package),
        (
            Source::Flatpak { .. }
            | Source::Snap
            | Source::Bundle
            | Source::Registered
            | Source::Store,
            _,
        ) => false,
        (Source::Apt, [wanted, ..]) if !wanted.contains(MARK_OF_AN_ARCHITECTURE) => false,
        (_, names) => !names.is_empty() && names.iter().all(is_name),
    }
}

fn read_old_packages(text: &str) -> Result<Vec<Going>, &'static str> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let lines: Vec<&str> = lines.collect();
    let (packages, end) = match lines[..] {
        [NO_PACKAGES] => return Ok(Vec::new()),
        [TITLE_OF_PACKAGES, ref packages @ .., end] => (packages, end),
        _ => return Err(ANOTHER_FORM),
    };
    let count = end.strip_prefix(START_OF_THE_COUNT);
    let count = count.and_then(|rest| rest.split_once(END_OF_THE_COUNT));
    let signed = packages
        .iter()
        .filter(|name| !name.ends_with(END_OF_A_SIGNATURE));
    let is_complete = count.is_some_and(|(count, _)| count == signed.count().to_string());
    let are_packages = packages.iter().all(|name| is_package(name));
    if packages.is_empty() || !is_complete || !are_packages {
        return Err(ANOTHER_FORM);
    }
    Ok(vec![Going {
        values: Vec::new(),
        compared: packages.join("\n"),
        told: packages.iter().map(|name| (*name).to_string()).collect(),
    }])
}

fn is_package(name: &str) -> bool {
    name.contains(MARK_OF_A_PACKAGE) && !name.contains([' ', '/'])
}

struct SnapRevision<'answer> {
    line: &'answer str,
    name: &'answer str,
    version: &'answer str,
    written_revision: &'answer str,
    revision: Option<u32>,
    is_active: bool,
}

pub(super) fn list_lines_of_snap<'answer>(
    text: &'answer str,
    wanted: &str,
) -> Result<(Vec<&'answer str>, Vec<String>), &'static str> {
    let revisions = read_snap_revisions(text)?.into_iter();
    let of_the_snap = revisions.filter(|revision| revision.name == wanted);
    Ok(of_the_snap
        .map(|revision| {
            let told = format!("{} {}", revision.name, revision.version);
            (revision.line, told)
        })
        .unzip())
}

fn read_snap_revisions(text: &str) -> Result<Vec<SnapRevision<'_>>, &'static str> {
    let mut lines = text.lines();
    let title = lines.next().unwrap_or_default();
    if !title.split_whitespace().eq(COLUMNS_OF_SNAPS) {
        return Err(ANOTHER_FORM);
    }
    let revisions: Option<Vec<SnapRevision>> = lines.map(read_snap_revision).collect();
    let revisions = revisions.filter(|revisions| !revisions.is_empty());
    revisions.ok_or(ANOTHER_FORM)
}

fn read_old_snap_revisions(text: &str) -> Result<Answer, &'static str> {
    let revisions = read_snap_revisions(text)?;
    let find_active = |name: &str| {
        let of_the_snap = |other: &&SnapRevision| other.is_active && other.name == name;
        let mut active = revisions.iter().filter(of_the_snap);
        active.next().filter(|_| active.next().is_none())
    };
    let mut answer = Answer::default();
    for old in revisions.iter().filter(|revision| !revision.is_active) {
        match compare_with_the_active_one(old, find_active(old.name)) {
            Ok((revision, active)) => answer.going.push(Going {
                values: vec![old.name.to_string(), revision.to_string()],
                compared: format!("{}\n{}", old.line, active.line),
                told: vec![old.describe()],
            }),
            Err(reason) => answer
                .left_alone
                .push(format!("{}: {reason}", old.describe())),
        }
    }
    Ok(answer)
}

fn compare_with_the_active_one<'revisions, 'answer>(
    old: &SnapRevision,
    active: Option<&'revisions SnapRevision<'answer>>,
) -> Result<(u32, &'revisions SnapRevision<'answer>), &'static str> {
    let active = active.ok_or(NOTHING_IN_USE)?;
    match (old.revision, active.revision) {
        (Some(revision), Some(in_use)) if revision < in_use => Ok((revision, active)),
        (Some(_), Some(_)) => Err(NEWER),
        _ => Err(FROM_A_FILE),
    }
}

impl SnapRevision<'_> {
    fn describe(&self) -> String {
        format!(
            "{} {}, revision {}",
            self.name, self.version, self.written_revision
        )
    }
}

fn read_snap_revision(line: &str) -> Option<SnapRevision<'_>> {
    let columns: Vec<&str> = line.split_whitespace().collect();
    let [name, version, revision, _, _, notes] = columns[..] else {
        return None;
    };
    let is_local = revision
        .strip_prefix(MARK_OF_A_LOCAL_REVISION)
        .is_some_and(|number| read_revision(number).is_some());
    let number = read_revision(revision);
    if !is_snap_name(name) || number.is_none() && !is_local {
        return None;
    }
    Some(SnapRevision {
        line,
        name,
        version,
        written_revision: revision,
        revision: number,
        is_active: !notes.split(',').any(|note| note == NOT_ACTIVE),
    })
}

pub(super) fn is_snap_name(text: &str) -> bool {
    let is_allowed = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit();
    let (name, instance) = text.split_once('_').unwrap_or((text, "only"));
    let mut words = name.split('-');
    text.len() <= LONGEST_SNAP_NAME
        && words.all(|word| !word.is_empty() && word.chars().all(is_allowed))
        && !instance.is_empty()
        && instance.chars().all(is_allowed)
}

pub(super) fn read_revision(text: &str) -> Option<u32> {
    let is_written_plainly = !text.is_empty()
        && text.len() <= MOST_DIGITS
        && !text.starts_with('0')
        && text.chars().all(|letter| letter.is_ascii_digit());
    text.parse().ok().filter(|_| is_written_plainly)
}
