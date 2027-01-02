use super::{ANOTHER_FORM, Answer, CHANGES_MORE, Removed, check_count};
use crate::applications::{Source, is_package_name};

const END_OF_THE_SUMMARY: &str = " not upgraded.";
const BEFORE_WHAT_IS_NOT_UPGRADED: &str = " to remove and ";
const NOTHING_IS_UPGRADED: &str = "0 upgraded";
const NOTHING_IS_INSTALLED: &str = "0 newly installed";
const REMOVES: &str = "Remv ";
const CHANGES: [&str; 3] = ["Inst ", "Conf ", "Purg "];
const HALF_INSTALLED: &str = " not fully installed or removed.";

pub(super) fn read(text: &str) -> Answer {
    let is_summary = |line: &&str| {
        line.ends_with(END_OF_THE_SUMMARY) && line.contains(BEFORE_WHAT_IS_NOT_UPGRADED)
    };
    let mut lines = text.lines();
    let summary = lines.find(is_summary).ok_or(ANOTHER_FORM)?;
    let count = read_count(summary)?;
    let steps = lines.filter(|line| !line.trim().is_empty());
    let removed = steps.map(read_step).collect::<Result<Vec<_>, _>>()?;
    check_count(count, &removed)?;
    Ok(removed)
}

fn read_count(summary: &str) -> Result<&str, &'static str> {
    let parts: Vec<&str> = summary.split(", ").collect();
    let [NOTHING_IS_UPGRADED, NOTHING_IS_INSTALLED, last] = parts[..] else {
        return Err(CHANGES_MORE);
    };
    let count = last.split_once(BEFORE_WHAT_IS_NOT_UPGRADED);
    count.map(|(count, _)| count).ok_or(ANOTHER_FORM)
}

fn read_step(line: &str) -> Result<Removed, &'static str> {
    let Some(step) = line.strip_prefix(REMOVES) else {
        let changes = CHANGES.iter().any(|change| line.starts_with(change));
        return Err(if changes || line.ends_with(HALF_INSTALLED) {
            CHANGES_MORE
        } else {
            ANOTHER_FORM
        });
    };
    read_removed(step).ok_or(ANOTHER_FORM)
}

fn read_removed(step: &str) -> Option<Removed> {
    let (name, rest) = step.split_once(" [")?;
    let (version, rest) = rest.split_once(']')?;
    let broken_meanwhile = rest.trim();
    let is_whole = broken_meanwhile.is_empty()
        || broken_meanwhile.starts_with('[') && broken_meanwhile.ends_with(']');
    let is_plain = !version.is_empty() && !version.contains([' ', '[']);
    (is_whole && is_plain && is_package_name(Source::Apt, name)).then(|| Removed {
        name: name.to_string(),
        version: version.to_string(),
    })
}
