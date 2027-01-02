use super::commands::CommandOffer;
use super::objection::Objection;
use super::offer::Offer;
use crate::exec::write_for_a_person;
use crate::model::{Item, Method, Size, State, Target, Tool};
use crate::providers::folder_reasons::{describe_reasons, identify};
use crate::units::format_size;

const RULE: &str = "Rule";
const FAMILY: &str = "Family";
const FOLDER: &str = "Folder";
const FOLDER_HOLDS: &str = "The folder holds";
const ALSO_CHANGES: &str = "May also change";
const SHOWN: &str = "What goes";
const RIGHTS: &str = "Rights";
const ADMINISTRATOR: &str = "administrator";
const START_OF_A_COMMAND: &str = "owner";

pub fn describe(offer: &Offer) -> Item {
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
            method: Method::Delete,
        },
        size: Size::Unknown,
        risk: offer.rule.risk,
        preselected: false,
        state: describe_state(offer.objection.as_ref()),
        last_used: None,
        blocked_by: Vec::new(),
    }
}

pub fn describe_command(offer: &CommandOffer, folder_holds: Size) -> Item {
    let CommandOffer {
        rule,
        offer,
        risk,
        objection,
        doubts,
    } = offer;
    let row = offer.row;
    let words = offer.target.find_command_line().unwrap_or_default();
    let mut folders = offer.target.list_changed_folders().map(identify);
    let mut details = vec![
        (RULE, rule.id.clone()),
        (FAMILY, rule.family.name().to_string()),
        (FOLDER, folders.next().unwrap_or_default()),
    ];
    if !row.empties_its_whole_place() && folder_holds.tells_something() {
        details.push((FOLDER_HOLDS, format_size(folder_holds)));
    }
    let also: Vec<String> = folders.collect();
    if !also.is_empty() {
        details.push((ALSO_CHANGES, also.join(", ")));
    }
    if let Target::Owner {
        shown: Some(shown), ..
    } = &offer.target
    {
        details.push((SHOWN, shown.lines().collect::<Vec<_>>().join(", ")));
    }
    if row.needs_administrator {
        details.push((RIGHTS, ADMINISTRATOR.to_string()));
    }
    let details = details.into_iter();
    Item {
        id: identify_command(&offer.target),
        tool: Tool::Clean,
        group: rule.name.clone(),
        label: write_for_a_person(words),
        details: details
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
        reasons_not_ticked: describe_reasons(doubts),
        target: offer.target.clone(),
        size: Size::Unknown,
        risk: *risk,
        preselected: false,
        state: describe_state(objection.as_ref()),
        last_used: None,
        blocked_by: Vec::new(),
    }
}

fn describe_state(objection: Option<&Objection>) -> State {
    match objection {
        Some(objection) => State::Skipped(objection.to_string()),
        None => State::Available,
    }
}

fn identify_command(target: &Target) -> String {
    let Target::Owner { command, extra, .. } = target else {
        return String::new();
    };
    let values = extra.iter().map(String::as_str);
    let parts = [START_OF_A_COMMAND, command.name()].into_iter();
    parts.chain(values).collect::<Vec<_>>().join(":")
}

pub fn read_rule_id(item: &Item) -> Option<&str> {
    if item.tool != Tool::Clean {
        return None;
    }
    let mut details = item.details.iter();
    let (_, id) = details.find(|(key, _)| key == RULE)?;
    Some(id)
}
