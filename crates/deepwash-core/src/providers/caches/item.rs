use super::objection::Objection;
use super::offer::Offer;
use crate::model::{Item, Size, State, Target, Tool};
use crate::providers::folder_reasons::{describe_reasons, identify};
use crate::safety::System;

pub(super) const RULE: &str = "Rule";
pub(super) const FAMILY: &str = "Family";

pub fn describe(offer: &Offer, system: System) -> Item {
    let details = [
        (RULE, offer.rule.id.as_str()),
        (FAMILY, offer.rule.family.name()),
    ];
    Item {
        id: identify(&offer.path),
        tool: Tool::Clean,
        group: offer.rule.name.clone(),
        label: identify(&offer.path),
        details: details
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .into(),
        reasons_not_ticked: describe_reasons(&offer.doubts),
        target: Target::Path {
            path: offer.path.clone(),
            root: offer.root.clone(),
            identity: offer.identity,
            method: offer.rule.choose_method(system),
        },
        size: Size::Unknown,
        risk: offer.rule.risk,
        preselected: false,
        state: describe_state(offer.objection.as_ref()),
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

pub(super) fn describe_state(objection: Option<&Objection>) -> State {
    match objection {
        Some(objection) => State::Skipped(objection.to_string()),
        None => State::Available,
    }
}

pub fn read_rule_id(item: &Item) -> Option<&str> {
    if item.tool != Tool::Clean {
        return None;
    }
    let mut details = item.details.iter();
    let (_, id) = details.find(|(key, _)| key == RULE)?;
    Some(id)
}
