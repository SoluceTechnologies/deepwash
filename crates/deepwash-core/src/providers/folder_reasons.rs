use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::model::{CancelToken, ProviderError, Size, Weight, WhyNotTicked};
use crate::sanitize::escape_text;
use crate::scan::Measured;
use crate::units::has_reached_age;

pub(super) trait Reason: Display {
    fn weigh(&self) -> Weight;
}

pub(super) enum DoubtAboutContents {
    PartlyUnreadable,
    AgeUnknown,
    Recent(u32),
}

pub(super) fn describe_reasons(reasons: &[impl Reason]) -> Vec<WhyNotTicked> {
    let reasons = reasons.iter();
    reasons
        .map(|reason| WhyNotTicked::new(reason.to_string(), reason.weigh()))
        .collect()
}

pub(super) fn find_unreadable_part(measured: &Measured) -> Option<DoubtAboutContents> {
    let is_partial = matches!(measured.size, Size::AtLeast(_) | Size::Unknown);
    is_partial.then_some(DoubtAboutContents::PartlyUnreadable)
}

pub(super) fn find_doubt_about_age(
    measured: &Measured,
    now: SystemTime,
    days: u32,
) -> Option<DoubtAboutContents> {
    match measured.newest {
        None => Some(DoubtAboutContents::AgeUnknown),
        Some(newest) if !has_reached_age(newest, now, days) => {
            Some(DoubtAboutContents::Recent(days))
        }
        Some(_) => None,
    }
}

pub(super) fn identify(path: &Path) -> String {
    escape_text(path.as_os_str())
}

pub(super) fn stop_if_cancelled(cancel: &CancelToken) -> Result<(), ProviderError> {
    if cancel.is_cancelled() {
        return Err(ProviderError::Cancelled);
    }
    Ok(())
}

pub(super) fn explain_unreadable_folders<'folder>(
    folders: impl IntoIterator<Item = &'folder PathBuf>,
    what_may_be_missing: &str,
) -> Option<String> {
    let folders: Vec<&PathBuf> = folders.into_iter().collect();
    let example = identify(folders.iter().min()?);
    let start = match folders.len() {
        1 => format!("'{example}' could not be read"),
        count => format!("{count} folders could not be read, such as '{example}'"),
    };
    Some(format!(
        "{start}. That is usual for the files of another account, such as the database of a \
         container. They are left alone. {what_may_be_missing} may be missing from this list."
    ))
}
