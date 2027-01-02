use super::commands::CommandOffer;
use super::item::{FAMILY, RULE, describe_state};
use crate::exec::write_with_variables;
use crate::model::{Item, Size, Target, Tool};
use crate::providers::folder_reasons::{describe_reasons, identify};
use crate::scan::Measured;
use crate::units::format_size;

const FOLDER: &str = "Folder";
const FILE: &str = "File";
pub const PATH: &str = "Path";
pub const COMMAND: &str = "Command";
const FOLDER_HOLDS: &str = "The folder holds";
pub const ALSO_CHANGES: &str = "May also change";
pub const WHAT_GOES: &str = "What goes";
pub const HELD_ELSEWHERE: &str = "Also held elsewhere";
const STAYS_USED: &str = "which stay used until the other folder lets go of them";
const RIGHTS: &str = "Rights";
const ADMINISTRATOR: &str = "administrator";
const START_OF_A_COMMAND: &str = "owner";

pub fn describe_command(offer: &CommandOffer, measured: &Measured) -> Item {
    let target = &offer.offer.target;
    let words = target.find_command_line().unwrap_or_default();
    let details = list_details(offer, measured).into_iter();
    Item {
        id: identify_command(target),
        tool: Tool::Clean,
        group: offer.rule.name.clone(),
        label: match target.find_path() {
            Some(path) if offer.offer.row.removes_entries() => identify(path),
            _ if words.is_empty() => offer.rule.name.clone(),
            _ => write_with_variables(words, target.list_variables_passed_on()),
        },
        details: details
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
        reasons_not_ticked: describe_reasons(&offer.doubts),
        target: target.clone(),
        size: Size::Unknown,
        risk: offer.risk,
        preselected: false,
        state: describe_state(offer.objection.as_ref()),
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

fn list_details(offer: &CommandOffer, measured: &Measured) -> Vec<(&'static str, String)> {
    let CommandOffer { rule, offer, .. } = offer;
    let (row, target) = (offer.row, &offer.target);
    let place = target.find_path().map(identify).unwrap_or_default();
    let place_name = match row.empties_a_folder() {
        _ if row.removes_entries() => PATH,
        true => FOLDER,
        false => FILE,
    };
    let mut details = vec![
        (RULE, rule.id.clone()),
        (FAMILY, rule.family.name().to_string()),
        (place_name, place),
    ];
    let holds_more = row.empties_a_folder() && !row.empties_its_whole_place();
    if holds_more && measured.size.tells_something() {
        details.push((FOLDER_HOLDS, format_size(measured.size)));
    }
    if measured.shared_bytes > 0 {
        let shared = format_size(Size::Exact(measured.shared_bytes));
        details.push((HELD_ELSEWHERE, format!("{shared}, {STAYS_USED}")));
    }
    let also: Vec<String> = target.list_folders_changed_too().map(identify).collect();
    if !also.is_empty() {
        details.push((ALSO_CHANGES, also.join(", ")));
    }
    if !offer.what_goes.is_empty() {
        details.push((WHAT_GOES, offer.what_goes.join(", ")));
    }
    let words = target.find_command_line().unwrap_or_default();
    if row.removes_entries() && !words.is_empty() {
        details.push((COMMAND, write_with_variables(words, &[])));
    }
    if row.needs_administrator {
        details.push((RIGHTS, ADMINISTRATOR.to_string()));
    }
    details
}

fn identify_command(target: &Target) -> String {
    let Target::Owner { command, extra, .. } = target else {
        return String::new();
    };
    let values = extra.iter().map(String::as_str);
    let parts = [START_OF_A_COMMAND, command.name()].into_iter();
    parts.chain(values).collect::<Vec<_>>().join(":")
}
