use std::path::PathBuf;

use super::needed_files::{list_folder, skip_what_is_not_here};
use crate::applications::machine::Machine;
use crate::safety::COMPULSORY_PART;

const DESCRIPTIONS: [&str; 2] = ["usr/share/metainfo", "usr/share/appdata"];
const LARGEST_DESCRIPTION: u64 = 2_000_000;
const START_OF_THE_MARK: &str = "<compulsory_for_desktop>";
const DESKTOP_THAT_RUNS: &str = "XDG_CURRENT_DESKTOP";

pub(super) fn list_compulsory_parts(
    machine: &Machine,
) -> Result<Vec<(PathBuf, &'static str)>, String> {
    let running = (machine.find_variable)(DESKTOP_THAT_RUNS);
    let running = running.map(|names| names.to_string_lossy().into_owned());
    let running = running.filter(|names| !names.is_empty());
    let mut parts = Vec::new();
    for folder in DESCRIPTIONS.map(|folder| machine.root.join(folder)) {
        for file in list_folder(machine, &folder)? {
            let content = machine.local.read_start(&file, LARGEST_DESCRIPTION);
            let content = skip_what_is_not_here(content, &file)?.unwrap_or_default();
            if is_compulsory(&String::from_utf8_lossy(&content), running.as_deref()) {
                parts.push((file, COMPULSORY_PART));
            }
        }
    }
    Ok(parts)
}

fn is_compulsory(description: &str, running: Option<&str>) -> bool {
    let mut desktops = description.split(START_OF_THE_MARK).skip(1);
    desktops.any(|after| {
        let desktop = after.split('<').next().unwrap_or_default().trim();
        running.is_none_or(|running| {
            let mut running = running.split(':');
            running.any(|running| running.trim().eq_ignore_ascii_case(desktop))
        })
    })
}
