mod apt;
mod dnf;
mod nevra;
mod pacman;
mod snap;
mod zypper;

use std::env::consts::ARCH;

use super::answer::Going;
pub(super) use nevra::{read_nevra, read_package};

use super::row::RemovalForm;
use crate::applications::Source;

const NATIVE: &str = "native";
const DEBIAN_NAMES: [(&str, &str); 4] = [
    ("aarch64", "arm64"),
    ("arm", "armhf"),
    ("x86", "i386"),
    ("x86_64", "amd64"),
];
const ANOTHER_FORM: &str = "its answer has another form than expected";
const CHANGES_MORE: &str =
    "it would also install, update, set up or change something, and not only remove";
const TAKES_ORPHANS: &str =
    "it would also remove packages that nothing needs any more, which it was told to keep";
const ANOTHER_ONE: &str = "it would remove other packages, and not the one that was asked for";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Removed {
    pub name: String,
    pub version: String,
}

type Answer = Result<Vec<Removed>, &'static str>;

pub(super) fn read_removal(
    form: RemovalForm,
    text: &str,
    wanted: &str,
) -> Result<Vec<Going>, &'static str> {
    let (source, removed) = match form {
        RemovalForm::Apt => (Source::Apt, apt::read(text)?),
        RemovalForm::Dnf => (Source::Dnf, dnf::read(text)?),
        RemovalForm::Zypper => (Source::Zypper, zypper::read(text)?),
        RemovalForm::Pacman => (Source::Pacman, pacman::read(text)?),
        RemovalForm::Snap => return snap::read(text, wanted),
    };
    if removed.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![describe_removed(source, wanted, removed)?])
}

pub(super) fn describe_removed(
    source: Source,
    wanted: &str,
    mut removed: Vec<Removed>,
) -> Result<Going, &'static str> {
    let short_name = (source == Source::Apt)
        .then(|| find_short_name(wanted))
        .flatten();
    let is_wanted = |one: &Removed| one.name == wanted || Some(one.name.as_str()) == short_name;
    removed.sort_by_key(|one| (!is_wanted(one), one.clone()));
    if !removed.first().is_some_and(is_wanted) {
        return Err(ANOTHER_ONE);
    }
    Ok(describe(wanted, &removed, is_wanted))
}

pub(super) fn find_short_name(wanted: &str) -> Option<&str> {
    let (name, architecture) = wanted.split_once(':')?;
    let is_of_this_computer =
        architecture == NATIVE || DEBIAN_NAMES.contains(&(ARCH, architecture));
    is_of_this_computer.then_some(name)
}

fn describe(wanted: &str, removed: &[Removed], is_wanted: impl Fn(&Removed) -> bool) -> Going {
    let others = removed.iter().filter(|one| !is_wanted(one));
    let mut values = vec![wanted.to_string()];
    values.extend(others.map(|one| one.name.clone()));
    values.dedup();
    let told = removed.iter();
    let told: Vec<String> = told
        .map(|one| format!("{} {}", one.name, one.version))
        .collect();
    Going {
        values,
        compared: told.join("\n"),
        told,
    }
}

fn check_count(written: &str, removed: &[Removed]) -> Result<(), &'static str> {
    if written == removed.len().to_string() {
        Ok(())
    } else {
        Err(ANOTHER_FORM)
    }
}
