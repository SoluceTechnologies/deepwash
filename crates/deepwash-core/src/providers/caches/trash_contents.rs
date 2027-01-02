use std::path::Path;

use super::listing::Problem;
use super::survey::Survey;
use crate::model::Item;
use crate::rules::{Family, Rule};
use crate::safety::System;
use crate::units::format_date_with_seconds;

const IN_IT: &str = "In it";
const FILES: &str = "files";
const NOTES: &str = "info";
const THINGS: &str = "things";

impl Survey<'_> {
    pub fn describe_trash(&self, rule: &Rule, trash: &Path) -> Option<(&'static str, String)> {
        if rule.family != Family::Trash {
            return None;
        }
        let holds_notes = self.system() == System::Linux;
        let folders = if holds_notes {
            vec![trash.join(FILES), trash.join(NOTES)]
        } else {
            vec![trash.to_path_buf()]
        };
        let counts = folders.iter().map(|folder| self.count_entries(folder));
        let counts: Vec<String> = counts.zip([THINGS, "notes"]).map(say_count).collect();
        let dates = folders.iter();
        let dates = dates.filter_map(|folder| Some(self.describe(folder).ok()?.modified));
        let changed = dates.max().map(format_date_with_seconds);
        let changed = changed.map(|date| format!(", last change {date}"));
        let text = format!("{}{}", counts.join(", "), changed.unwrap_or_default());
        Some((IN_IT, text))
    }

    pub fn is_trash_as_shown(&self, item: &Item, rule: &Rule, trash: &Path) -> bool {
        self.describe_trash(rule, trash).is_none_or(|(key, now)| {
            let mut details = item.details.iter();
            details.any(|(name, shown)| name == key && *shown == now)
        })
    }

    fn count_entries(&self, folder: &Path) -> Option<usize> {
        match self.list(folder) {
            Ok(listing) if listing.unreadable_entry.is_some() => None,
            Ok(listing) => Some(listing.entries.len()),
            Err(Problem::Missing) => Some(0),
            Err(Problem::NeedsPermission | Problem::OnARemoteMount(_) | Problem::Unreadable(_)) => {
                None
            }
        }
    }
}

fn say_count((count, things): (Option<usize>, &str)) -> String {
    let Some(count) = count else {
        return format!("{things} that cannot be counted");
    };
    let things = if count == 1 {
        things.trim_end_matches('s')
    } else {
        things
    };
    format!("{count} {things}")
}
