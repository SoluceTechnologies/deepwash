use std::path::Path;

use super::doubt::describe_doubts;
use super::offer::Offer;
use crate::model::{Item, Method, Size, State, Target, Tool};
use crate::sanitize::escape_text;

const RULE: &str = "Rule";
const FAMILY: &str = "Family";

pub fn describe(offer: &Offer) -> Item {
    let below_root = offer.path.strip_prefix(&offer.root).unwrap_or(&offer.path);
    let details = [
        (RULE, offer.rule.id.as_str()),
        (FAMILY, offer.rule.family.name()),
    ];
    Item {
        id: identify(&offer.path),
        tool: Tool::Clean,
        group: offer.rule.name.clone(),
        label: escape_text(below_root.as_os_str()),
        details: details
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .into(),
        reasons_not_ticked: describe_doubts(&offer.doubts),
        target: Target::Path {
            path: offer.path.clone(),
            root: offer.root.clone(),
            identity: offer.identity,
            method: Method::Delete,
        },
        size: Size::Unknown,
        risk: offer.rule.risk,
        preselected: false,
        state: match &offer.objection {
            Some(objection) => State::Skipped(objection.to_string()),
            None => State::Available,
        },
        last_used: None,
        blocked_by: Vec::new(),
    }
}

pub fn identify(path: &Path) -> String {
    escape_text(path.as_os_str())
}

pub fn read_rule_id(item: &Item) -> Option<&str> {
    let mut details = item.details.iter();
    let (_, id) = details.find(|(key, _)| key == RULE)?;
    Some(id)
}
