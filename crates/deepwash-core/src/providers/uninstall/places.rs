use super::shared::read_trace;
use super::{LeftoverKind, Tie, WhenItGoes};
use crate::applications::{Application, TraceKind};
use crate::safety::System;

pub(super) const ROOT: &str = "";
pub(super) const HOME: &str = "~";
pub(super) const LOCAL_DATA_OF_WINDOWS: &str = "%LOCALAPPDATA%";
pub(super) const FOLDERS_BY_NAME: [&str; 2] = ["Library", "Application Support"];
pub(super) const GROUP_CONTAINERS: [&str; 2] = ["Library", "Group Containers"];
const TEXT: &str = "{}";
const DAYS_OF_A_SNAPSHOT: u32 = 30;

const LIBRARY_OF_MACOS: &str = "https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/MacOSXDirectories/MacOSXDirectories.html";
const PREFERENCES_OF_MACOS: &str = "https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/UserDefaults/AboutPreferenceDomains/AboutPreferenceDomains.html";
const SANDBOX_OF_MACOS: &str = "https://developer.apple.com/documentation/security/migrating-your-app-s-files-to-its-app-sandbox-container";
const PAGES_OF_WEBKIT: &str = "https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/WebsiteData/Cocoa/WebsiteDataStoreCocoa.mm";
const AGENTS_OF_MACOS: &str = "launchd.plist(5)";
const FOLDERS_OF_FLATPAK: &str = "https://docs.flatpak.org/en/latest/sandbox-permissions.html";
const FOLDERS_OF_SNAP: &str = "https://snapcraft.io/docs/reference/administration/data-locations/";
const FOLDERS_OF_THE_STORE: &str =
    "https://learn.microsoft.com/en-us/windows/uwp/get-started/fileio-learning-track";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub trace: TraceKind,
    pub path: &'static str,
    pub kind: LeftoverKind,
    pub tie: Tie,
    pub goes: WhenItGoes,
    pub source: &'static str,
}

pub fn list_places(system: System) -> &'static [Place] {
    match system {
        System::Linux => LINUX,
        System::MacOs => MACOS,
        System::Windows => WINDOWS,
    }
}

pub(super) fn tell_when_it_goes(system: System, application: &Application) -> WhenItGoes {
    let traces = application.identifiers.iter().filter_map(read_trace);
    let places = traces.flat_map(|(trace, _)| {
        let places = list_places(system).iter();
        places.filter(move |place| place.trace == trace)
    });
    let mut certain = places
        .map(|place| place.goes)
        .filter(|goes| goes.is_certain());
    certain.next().unwrap_or(WhenItGoes::OnlyWhenChosen)
}

const LINUX: &[Place] = &[
    Place {
        trace: TraceKind::FlatpakData,
        path: "~/.var/app/{}/cache",
        kind: LeftoverKind::Cache,
        tie: Tie::Identifier,
        goes: WhenItGoes::OnlyWhenChosen,
        source: FOLDERS_OF_FLATPAK,
    },
    Place {
        trace: TraceKind::FlatpakData,
        path: "~/.var/app/{}",
        kind: LeftoverKind::Data,
        tie: Tie::Identifier,
        goes: WhenItGoes::OnlyWhenChosen,
        source: FOLDERS_OF_FLATPAK,
    },
    Place {
        trace: TraceKind::SnapData,
        path: "~/snap/{}",
        kind: LeftoverKind::Data,
        tie: Tie::Identifier,
        goes: WhenItGoes::WithTheApplicationButASnapshotStays {
            days: DAYS_OF_A_SNAPSHOT,
        },
        source: FOLDERS_OF_SNAP,
    },
    Place {
        trace: TraceKind::SnapData,
        path: "/var/snap/{}",
        kind: LeftoverKind::Data,
        tie: Tie::Identifier,
        goes: WhenItGoes::WithTheApplicationButASnapshotStays {
            days: DAYS_OF_A_SNAPSHOT,
        },
        source: FOLDERS_OF_SNAP,
    },
];

const MACOS: &[Place] = &[
    of_a_bundle("~/Library/Caches/{}", LeftoverKind::Cache, LIBRARY_OF_MACOS),
    of_a_bundle(
        "~/Library/Preferences/{}.plist",
        LeftoverKind::Settings,
        PREFERENCES_OF_MACOS,
    ),
    of_a_bundle(
        "~/Library/Application Support/{}",
        LeftoverKind::Data,
        LIBRARY_OF_MACOS,
    ),
    of_a_bundle(
        "~/Library/Containers/{}",
        LeftoverKind::Data,
        SANDBOX_OF_MACOS,
    ),
    of_a_bundle(
        "~/Library/Application Scripts/{}",
        LeftoverKind::Data,
        SANDBOX_OF_MACOS,
    ),
    of_a_bundle("~/Library/WebKit/{}", LeftoverKind::Data, PAGES_OF_WEBKIT),
    Place {
        tie: Tie::Program,
        ..of_a_bundle(
            "~/Library/LaunchAgents/{}",
            LeftoverKind::Agent,
            AGENTS_OF_MACOS,
        )
    },
];

const WINDOWS: &[Place] = &[Place {
    trace: TraceKind::StoreData,
    path: "%LOCALAPPDATA%/Packages/{}",
    kind: LeftoverKind::Data,
    tie: Tie::Identifier,
    goes: WhenItGoes::WithTheApplication,
    source: FOLDERS_OF_THE_STORE,
}];

const fn of_a_bundle(path: &'static str, kind: LeftoverKind, source: &'static str) -> Place {
    Place {
        trace: TraceKind::BundleIdentifier,
        path,
        kind,
        tie: Tie::Identifier,
        goes: WhenItGoes::OnlyWhenChosen,
        source,
    }
}

pub(super) struct WrittenPlace {
    pub start: &'static str,
    pub folders: Vec<String>,
    pub name: String,
}

impl WrittenPlace {
    pub fn list_names(&self) -> impl Iterator<Item = &str> {
        let folders = self.folders.iter().chain([&self.name]);
        folders.map(String::as_str)
    }
}

impl Place {
    pub(super) fn write(&self, text: &str) -> Option<WrittenPlace> {
        let (start, below) = self.path.split_once('/')?;
        let (folders, name) = below.rsplit_once('/')?;
        let write = |part: &str| part.replace(TEXT, text);
        Some(WrittenPlace {
            start,
            folders: folders.split('/').map(write).collect(),
            name: write(name),
        })
    }
}

pub(super) fn is_one_plain_name(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('.')
        && text.trim() == text
        && !text.contains(['/', '\\', ':'])
        && !text.contains(char::is_control)
}
