use deepwash_core::model::{Item, Target};
use deepwash_core::providers::{
    ANSWER, CHANGES, DELETES, FOUND, SOURCE, WHY, find_upkeep_detail, is_upkeep_report, read_need,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct UpkeepEntry {
    pub kind: &'static str,
    pub need: &'static str,
    pub answer: Option<String>,
    pub found: Option<String>,
    pub why: Option<String>,
    pub changes: Option<String>,
    pub deletes: Option<String>,
    pub shows_more: Option<String>,
    pub source: Option<String>,
}

impl UpkeepEntry {
    pub fn describe(item: &Item) -> Option<Self> {
        let need = read_need(item)?.name();
        let find = |name| find_upkeep_detail(item, name).map(str::to_string);
        let shows_more = match &item.target {
            Target::Report { shows_more } if is_upkeep_report(item) => Some(shows_more.clone()),
            _ => None,
        };
        Some(Self {
            kind: if is_upkeep_report(item) {
                "report"
            } else {
                "task"
            },
            need,
            answer: find(ANSWER),
            found: find(FOUND),
            why: find(WHY),
            changes: find(CHANGES),
            deletes: find(DELETES),
            shows_more,
            source: find(SOURCE),
        })
    }
}
