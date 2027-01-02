use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::listing::Problem;
use super::moved_folders::{Trust, is_at_or_below};
use super::survey::Survey;
use crate::model::{FileIdentity, Item, Method, Risk, State, Target, Tool, WhyNotAvailable};
use crate::platform::{Kind, Meta, Mounts};
use crate::providers::folder_reasons::identify;
use crate::rules::RuleBook;
use crate::safety::System;
use crate::scan::Measured;

pub(super) const SMALLEST_UNKNOWN_FOLDER: u64 = 100_000_000;
pub const NO_RULE_KNOWS_THEM: &str = "Large folders that no rule knows";
const NO_RULE: &str = "no cleanup rule knows this folder, so Deepwash never removes it. Look at \
    what is in it: when you need nothing of it, you can remove it by hand";
const ONLY_SHOWN: &str = "only shown";
const SOURCE: &str = "Source";
const CACHE_OF_A_PROGRAM: &str = "cache";

enum Place {
    Home(&'static str),
    Root(&'static str),
}

struct Advice {
    system: System,
    place: Place,
    name: &'static str,
    advice: &'static str,
    source: &'static str,
}

const MODEL_OF_CHROME: Advice = Advice {
    system: System::Linux,
    place: Place::Home(".config/google-chrome/OptGuideOnDeviceModel"),
    name: "AI model of Chrome",
    advice: "Chrome downloaded this model, and removes it itself: in the settings of Chrome, open \
        'AI Innovations' and turn off 'On-device AI'",
    source: "https://support.google.com/chrome/answer/16961953",
};
const FOLDERS_WITH_ADVICE: [Advice; 5] = [
    MODEL_OF_CHROME,
    Advice {
        system: System::MacOs,
        place: Place::Home("Library/Application Support/Google/Chrome/OptGuideOnDeviceModel"),
        ..MODEL_OF_CHROME
    },
    Advice {
        system: System::Windows,
        place: Place::Home("AppData/Local/Google/Chrome/User Data/OptGuideOnDeviceModel"),
        ..MODEL_OF_CHROME
    },
    Advice {
        system: System::Windows,
        place: Place::Root("Windows.old"),
        name: "Previous version of Windows",
        advice: "without it there is no way back to the version before. Windows removes it itself: \
            in Settings, open System, then Storage, and choose the previous version of Windows in \
            the cleanup recommendations or the temporary files",
        source: "https://support.microsoft.com/en-us/windows/delete-your-previous-version-of-windows-f8b26680-e083-c710-b757-7567d69dbb74",
    },
    Advice {
        system: System::Linux,
        place: Place::Root("var/lib/systemd/coredump"),
        name: "Core dumps of systemd",
        advice: "these are the core dumps of programs that crashed, and systemd removes them after \
            a few days by default. 'coredumpctl list' shows them",
        source: "https://www.freedesktop.org/software/systemd/man/latest/systemd-coredump.html",
    },
];

pub struct FolderToReport {
    pub path: PathBuf,
    identity: FileIdentity,
    advice: Option<&'static Advice>,
}

pub fn is_unknown_folder(item: &Item) -> bool {
    item.tool == Tool::Clean && item.group == NO_RULE_KNOWS_THEM
}

impl Survey<'_> {
    pub fn find_folders_to_report(
        &self,
        rules: &RuleBook,
        offered: &[PathBuf],
        mounts: &Mounts,
        unreadable: &mut HashSet<PathBuf>,
    ) -> Vec<FolderToReport> {
        let known = self.list_known_places(rules, offered);
        let mut found = Vec::new();
        for parent in self.list_folders_of_caches() {
            match self.list_caches_in(&parent) {
                Ok(caches) => found.extend(caches),
                Err(Problem::Unreadable(_)) => {
                    unreadable.insert(parent);
                }
                Err(Problem::Missing | Problem::NeedsPermission | Problem::OnARemoteMount(_)) => {}
            }
        }
        found.retain(|(path, _)| {
            !self.is_cancelled()
                && mounts.at_or_below(path).is_none()
                && !self.is_around_what_must_stay(path)
                && !self.may_hold_another_folder(path)
                && !known.iter().any(|place| place.meets(path))
        });
        let found = found.into_iter().map(|(path, meta)| FolderToReport {
            path,
            identity: meta.identity,
            advice: None,
        });
        found.chain(self.find_folders_with_advice()).collect()
    }

    fn list_folders_of_caches(&self) -> Vec<PathBuf> {
        let usual = match self.system() {
            System::Linux => ".cache",
            System::MacOs => "Library/Caches",
            System::Windows => "AppData/Local",
        };
        let starts = self.starts();
        let moved = starts.moved_folders.iter();
        let moved =
            moved.filter(|moved| moved.usual == usual && moved.trust == Trust::InsideTheHome);
        let moved = moved.map(|moved| moved.folder.clone());
        let folders = [join(self.home(), usual)].into_iter().chain(moved);
        let mut found: Vec<PathBuf> = Vec::new();
        for folder in folders.filter_map(|folder| self.resolve_folder(&folder).ok()) {
            if !found.contains(&folder) {
                found.push(folder);
            }
        }
        found
    }

    fn list_caches_in(&self, parent: &Path) -> Result<Vec<(PathBuf, Meta)>, Problem> {
        let listing = self.list(parent)?;
        let entries = listing.entries.iter();
        let folders = entries.filter(|entry| entry.meta.kind == Kind::Dir);
        let folders = folders.map(|entry| (parent.join(&entry.name), entry.meta.clone()));
        if self.system() != System::Windows {
            return Ok(folders.collect());
        }
        let caches =
            folders.filter_map(|(folder, _)| self.look_at(&folder.join(CACHE_OF_A_PROGRAM)));
        Ok(caches.collect())
    }

    fn look_at(&self, folder: &Path) -> Option<(PathBuf, Meta)> {
        let meta = self.describe(folder).ok()?;
        (meta.kind == Kind::Dir).then_some(())?;
        Some((self.resolve(folder).ok()?, meta))
    }

    fn may_hold_another_folder(&self, path: &Path) -> bool {
        let starts = self.starts();
        let mut moved = starts.moved_folders.iter();
        self.find_variable_that_leads_around(path).is_some()
            || moved.any(|moved| is_at_or_below(&moved.folder, path))
    }

    fn find_folders_with_advice(&self) -> Vec<FolderToReport> {
        let rows = FOLDERS_WITH_ADVICE.iter();
        let rows = rows.filter(|row| row.system == self.system());
        let found = rows.filter_map(|row| {
            let folder = match row.place {
                Place::Home(below) => join(self.home(), below),
                Place::Root(below) => join(
                    &self.surroundings.owner_tools.find_root_of_the_disk()?,
                    below,
                ),
            };
            let (path, meta) = self.look_at(&folder)?;
            Some(FolderToReport {
                path,
                identity: meta.identity,
                advice: Some(row),
            })
        });
        found.collect()
    }
}

impl FolderToReport {
    pub fn describe(&self, measured: &Measured, smallest: u64) -> Option<Item> {
        let is_worth_a_line = match self.advice {
            Some(_) => measured.entries > 0 || measured.unreadable_folders > 0,
            None => measured.size.known_bytes() > smallest,
        };
        is_worth_a_line.then_some(())?;
        let (name, reason) = self
            .advice
            .map_or((NO_RULE_KNOWS_THEM, NO_RULE), |row| (row.name, row.advice));
        let source = self.advice.map(|row| (SOURCE.into(), row.source.into()));
        Some(Item {
            id: identify(&self.path),
            tool: Tool::Clean,
            group: name.into(),
            label: identify(&self.path),
            details: source.into_iter().collect(),
            reasons_not_ticked: Vec::new(),
            target: Target::Path {
                root: self.path.parent().unwrap_or(&self.path).to_path_buf(),
                path: self.path.clone(),
                identity: self.identity,
                method: Method::Delete,
            },
            size: measured.size,
            risk: Risk::Data,
            preselected: false,
            state: State::Skipped(WhyNotAvailable::new(reason, ONLY_SHOWN)),
            last_used: measured.newest,
            blocked_by: Vec::new(),
            stops_first: Vec::new(),
        })
    }
}

fn join(folder: &Path, below: &str) -> PathBuf {
    let names = below.split('/');
    names.fold(folder.to_path_buf(), |path, name| path.join(name))
}
