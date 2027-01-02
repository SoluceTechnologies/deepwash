mod apt;
mod dnf;
mod pacman;
mod snap;
mod zypper;

use super::answer::Going;
use super::row::RemovalForm;
use crate::applications::{Source, leave_out_architecture};

const ANOTHER_FORM: &str = "its answer has another form than expected";
const CHANGES_MORE: &str =
    "it would also install, update, set up or change something, and not only remove";
const TAKES_ORPHANS: &str =
    "it would also remove packages that nothing needs any more, which it was told to keep";
const ANOTHER_ONE: &str = "it would remove other packages, and not the one that was asked for";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Removed {
    name: String,
    version: String,
}

type Answer = Result<Vec<Removed>, &'static str>;

pub(super) fn read_removal(
    form: RemovalForm,
    text: &str,
    wanted: &str,
) -> Result<Vec<Going>, &'static str> {
    let (source, mut removed) = match form {
        RemovalForm::Apt => (Source::Apt, apt::read(text)?),
        RemovalForm::Dnf => (Source::Dnf, dnf::read(text)?),
        RemovalForm::Zypper => (Source::Zypper, zypper::read(text)?),
        RemovalForm::Pacman => (Source::Pacman, pacman::read(text)?),
        RemovalForm::Snap => return snap::read(text, wanted),
    };
    if removed.is_empty() {
        return Ok(Vec::new());
    }
    let is_wanted = |one: &Removed| {
        one.name == wanted
            || source == Source::Apt && one.name == leave_out_architecture(source, wanted)
    };
    removed.sort_by_key(|one| (!is_wanted(one), one.clone()));
    if !removed.first().is_some_and(is_wanted) {
        return Err(ANOTHER_ONE);
    }
    Ok(vec![describe(wanted, &removed, is_wanted)])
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
