use std::path::Path;

use super::Need;
use crate::applications::NotLocal;
use crate::sanitize::clean_text;

const MOST_NAMES: usize = 10;
const MOST_DOUBTS: usize = 3;
const LONGEST_NAME: usize = 200;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Answer {
    pub need: Need,
    pub details: Vec<String>,
    pub deletes: Vec<String>,
}

impl Answer {
    fn without_details(need: Need) -> Self {
        Self {
            need,
            details: Vec::new(),
            deletes: Vec::new(),
        }
    }

    pub fn needed(why: impl Into<String>) -> Self {
        Self::without_details(Need::Needed(why.into()))
    }

    pub fn not_needed(why: impl Into<String>) -> Self {
        Self::without_details(Need::NotNeeded(why.into()))
    }

    pub fn unknown(why: impl Into<String>) -> Self {
        Self::without_details(Need::Unknown(why.into()))
    }

    pub fn does_not_apply(why: impl Into<String>) -> Self {
        Self::without_details(Need::DoesNotApply(why.into()))
    }

    pub fn on_request() -> Self {
        Self::without_details(Need::OnRequest)
    }

    pub fn and_deletes(self, names: &[String]) -> Self {
        Self {
            deletes: list_some(names, MOST_NAMES, "others"),
            ..self
        }
    }
}

#[derive(Default)]
pub(super) struct Search {
    pub found: Vec<String>,
    pub doubts: Vec<String>,
    pub notes: Vec<String>,
}

impl Search {
    pub fn doubt(&mut self, place: &Path, problem: &NotLocal) {
        let shown = clean_text(place.as_os_str());
        self.doubts.push(format!("'{shown}' {problem}"));
    }

    pub fn doubt_unless_missing(&mut self, place: &Path, problem: &NotLocal) {
        if !matches!(problem, NotLocal::Missing) {
            self.doubt(place, problem);
        }
    }

    pub fn judge(self, describe: impl Fn(usize) -> String, nothing: &str) -> Answer {
        let need = match (self.found.len(), self.doubts.len()) {
            (0, 0) => Need::NotNeeded(nothing.into()),
            (0, 1) => Need::Unknown("Nothing was found, but one place could not be judged".into()),
            (0, count) => Need::Unknown(format!(
                "Nothing was found, but {count} places could not be judged"
            )),
            (count, _) => Need::Needed(describe(count)),
        };
        let mut details = list_some(&self.found, MOST_NAMES, "others");
        let doubts = list_some(
            &self.doubts,
            MOST_DOUBTS,
            "other places that were not judged",
        );
        details.extend(doubts.into_iter().chain(self.notes));
        Answer {
            details,
            ..Answer::without_details(need)
        }
    }
}

pub(super) fn count_things(count: usize, one: &str, many: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        count => format!("{count} {many}"),
    }
}

fn list_some(names: &[String], most: usize, rest: &str) -> Vec<String> {
    let shown = names.iter().take(most).map(|name| clean_name(name));
    let left_out = names.len().saturating_sub(most);
    let last = (left_out > 0).then(|| format!("and {left_out} {rest}"));
    shown.chain(last).collect()
}

fn clean_name(name: &str) -> String {
    let mut shortened: String = name.chars().take(LONGEST_NAME).collect();
    if shortened.len() < name.len() {
        shortened.push('…');
    }
    clean_text(shortened.as_ref())
}
