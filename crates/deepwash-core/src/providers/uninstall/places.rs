use super::{LeftoverKind, Tie};
use crate::applications::TraceKind;
use crate::safety::System;

pub(super) const HOME: &str = "~";
pub(super) const LOCAL_DATA_OF_WINDOWS: &str = "%LOCALAPPDATA%";
const TEXT: &str = "{}";

const LIBRARY_OF_MACOS: &str = "https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/MacOSXDirectories/MacOSXDirectories.html";
const FOLDERS_OF_AN_APPLICATION: &str = "https://developer.apple.com/library/archive/documentation/General/Conceptual/MOSXAppProgrammingGuide/AppRuntime/AppRuntime.html";
const PREFERENCES_OF_MACOS: &str = "https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/UserDefaults/AboutPreferenceDomains/AboutPreferenceDomains.html";
const SANDBOX_OF_MACOS: &str = "https://developer.apple.com/documentation/security/migrating-your-app-s-files-to-its-app-sandbox-container";
const PAGES_OF_WEBKIT: &str = "https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/WebsiteData/Cocoa/WebsiteDataStoreCocoa.mm";
const AGENTS_OF_MACOS: &str = "https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html";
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
    pub source: &'static str,
}

pub fn list_places(system: System) -> &'static [Place] {
    match system {
        System::Linux => LINUX,
        System::MacOs => MACOS,
        System::Windows => WINDOWS,
    }
}

const LINUX: &[Place] = &[
    Place {
        trace: TraceKind::FlatpakData,
        path: "~/.var/app/{}/cache",
        kind: LeftoverKind::Cache,
        tie: Tie::Identifier,
        source: FOLDERS_OF_FLATPAK,
    },
    Place {
        trace: TraceKind::FlatpakData,
        path: "~/.var/app/{}",
        kind: LeftoverKind::Data,
        tie: Tie::Identifier,
        source: FOLDERS_OF_FLATPAK,
    },
    Place {
        trace: TraceKind::SnapData,
        path: "~/snap/{}",
        kind: LeftoverKind::Data,
        tie: Tie::Identifier,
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
        trace: TraceKind::BundleIdentifier,
        path: "~/Library/Application Support/{}",
        kind: LeftoverKind::Data,
        tie: Tie::NameInInformation,
        source: FOLDERS_OF_AN_APPLICATION,
    },
    Place {
        trace: TraceKind::BundleIdentifier,
        path: "~/Library/LaunchAgents/{}",
        kind: LeftoverKind::Agent,
        tie: Tie::Program,
        source: AGENTS_OF_MACOS,
    },
];

const WINDOWS: &[Place] = &[Place {
    trace: TraceKind::StoreData,
    path: "%LOCALAPPDATA%/Packages/{}",
    kind: LeftoverKind::Data,
    tie: Tie::Identifier,
    source: FOLDERS_OF_THE_STORE,
}];

const fn of_a_bundle(path: &'static str, kind: LeftoverKind, source: &'static str) -> Place {
    Place {
        trace: TraceKind::BundleIdentifier,
        path,
        kind,
        tie: Tie::Identifier,
        source,
    }
}

impl Place {
    pub(super) fn start(&self) -> &'static str {
        let (start, _) = self.path.split_once('/').unwrap_or((self.path, ""));
        start
    }

    pub(super) fn list_shared_folders(&self) -> Vec<String> {
        let names = self.path.split('/').skip(1);
        let shared = names.take_while(|name| !name.contains(TEXT));
        shared.map(str::to_string).collect()
    }

    pub(super) fn write_names(&self, text: &str) -> Option<Vec<String>> {
        let names = self.path.split('/').skip(1);
        let write = |name: &str| name.replace(TEXT, text);
        is_one_plain_name(text).then(|| names.map(write).collect())
    }
}

fn is_one_plain_name(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('.')
        && text.trim() == text
        && !text.contains(['/', '\\', ':'])
        && !text.contains(char::is_control)
}
