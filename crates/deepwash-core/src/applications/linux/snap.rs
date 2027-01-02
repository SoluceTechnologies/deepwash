use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::desktop_entries::{DesktopEntry, choose_name, read_folder};
use crate::applications::fields::{Entries, clean_field};
use crate::applications::machine::Machine;
use crate::applications::names::is_snap;
use crate::applications::{Application, Identifier, Installed, Marking, Source, TraceKind};
use crate::exec::SNAPS;
use crate::model::Size;
use crate::platform::metadata;
use crate::sanitize::clean_text;

const ENTRIES: &str = "var/lib/snapd/desktop/applications";
const DATA: &str = "snap";
const FILES: &str = "var/lib/snapd/snaps";
const COMMAND_FOLDERS: [&str; 2] = ["snap/bin", "var/lib/snapd/snap/bin"];
const COLUMN_TITLES: &str = "Name";
const SYSTEM_KINDS: [&str; 6] = ["base", "core", "gadget", "kernel", "os", "snapd"];
const NEEDED_BY_SNAPS: &str = "the other snaps need it";
const MARKS_OF_A_KNOWN_PUBLISHER: [char; 2] = ['*', '✓'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Snap {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub is_part_of_the_system: bool,
}

pub(super) fn list(machine: &Machine) -> Installed {
    let snaps = match machine.ask_about_everything(&SNAPS) {
        Ok(Some(answer)) => read_snaps(&answer),
        Ok(None) => return judge_a_missing_program(machine),
        Err(why) => return Installed::failed(Source::Snap, why),
    };
    let mut installed = Installed::default();
    let entries = read_folder(&machine.local, &machine.root.join(ENTRIES));
    let damage = snaps.explain_damage().into_iter();
    for why in damage.chain(entries.problems) {
        installed.add_problem(Source::Snap, why);
    }
    let commands = list_commands(machine);
    let sizes = add_sizes_of_files(machine);
    for snap in snaps.read {
        let start_of_entries = write_start_of_entries(&snap.name);
        let is_own = |entry: &&DesktopEntry| {
            let file = entry.file.file_name().and_then(|name| name.to_str());
            let after = file.and_then(|file| file.strip_prefix(&start_of_entries));
            after.is_some()
        };
        let own_entries: Vec<&DesktopEntry> = entries.visible.iter().filter(is_own).collect();
        let has_something_to_start = !own_entries.is_empty() || commands.contains(&snap.name);
        let is_an_application = has_something_to_start && !snap.is_part_of_the_system;
        let marking = if snap.is_part_of_the_system {
            Marking::Needed(NEEDED_BY_SNAPS)
        } else {
            Marking::Ordinary
        };
        let application = Application {
            marking,
            version: snap.version,
            publisher: snap.publisher,
            size: sizes.get(&snap.name).copied().unwrap_or(Size::Unknown),
            identifiers: vec![Identifier::SnapName(snap.name.clone())],
            ..Application::new(Source::Snap, choose_name(&snap.name, &own_entries))
        };
        if is_an_application {
            installed.applications.push(application);
        } else {
            installed.others.push(application);
        }
    }
    installed.tell_when_whole(TraceKind::SnapData)
}

fn judge_a_missing_program(machine: &Machine) -> Installed {
    let folders = [machine.home.join(DATA), machine.root.join(FILES)];
    for folder in folders {
        let shown = clean_text(folder.as_os_str());
        let why = match machine.local.holds_something(&folder) {
            Ok(false) => continue,
            Ok(true) => format!("'{shown}' belongs to snaps, but snap was not found in PATH"),
            Err(problem) => format!("'{shown}' {problem}"),
        };
        return Installed::failed(Source::Snap, why);
    }
    Installed::default().tell_when_whole(TraceKind::SnapData)
}

fn write_start_of_entries(snap: &str) -> String {
    match snap.split_once('_') {
        Some((name, key)) => format!("{name}+{key}_"),
        None => format!("{snap}_"),
    }
}

pub(super) fn read_snaps(answer: &str) -> Entries<Snap> {
    let lines = answer.lines().filter(|line| !line.trim().is_empty());
    let is_title = |line: &&str| line.split_whitespace().next() == Some(COLUMN_TITLES);
    Entries::read_all(lines.skip_while(is_title), read_snap)
}

fn read_snap(line: &str) -> Option<Snap> {
    let columns: Vec<&str> = line.split_whitespace().collect();
    let [name, version, _revision, _tracking, publisher, notes] = columns.try_into().ok()?;
    is_snap(name).then(|| Snap {
        name: name.to_string(),
        version: clean_field(version),
        publisher: clean_field(publisher.trim_end_matches(MARKS_OF_A_KNOWN_PUBLISHER)),
        is_part_of_the_system: notes.split(',').any(|note| SYSTEM_KINDS.contains(&note)),
    })
}

fn list_commands(machine: &Machine) -> Vec<String> {
    let folders = COMMAND_FOLDERS.map(|folder| machine.root.join(folder));
    let listings = folders.map(|folder| list_if_local(machine, &folder));
    let commands = listings.iter().flatten();
    let names = commands.filter_map(|command| command.file_name()?.to_str());
    names
        .filter_map(|name| name.split('.').next())
        .map(str::to_string)
        .collect()
}

fn list_if_local(machine: &Machine, folder: &Path) -> Vec<PathBuf> {
    let listing = machine.local.list_folder(folder);
    listing.unwrap_or_default()
}

fn add_sizes_of_files(machine: &Machine) -> HashMap<String, Size> {
    let mut sizes = HashMap::new();
    for file in list_if_local(machine, &machine.root.join(FILES)) {
        let name = file.file_name().and_then(|name| name.to_str());
        let Some((name, _revision)) = name.and_then(|name| name.rsplit_once('_')) else {
            continue;
        };
        let found = metadata(&file).ok();
        let bytes = found.and_then(|found| found.allocated);
        let size = bytes.map_or(Size::Unknown, Size::Estimated);
        let total = sizes.entry(name.to_string()).or_insert(Size::Exact(0));
        *total = *total + size;
    }
    sizes
}
