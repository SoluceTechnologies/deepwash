use crate::safety::protected::profile_caches::list_profile_caches;
use crate::safety::system::System;

type AllowedOpening = (&'static str, &'static str, &'static [&'static str]);

const CHROMIUM: &[&str] = &[
    "*/Cache",
    "*/Code Cache",
    "*/DawnGraphiteCache",
    "*/DawnWebGPUCache",
    "*/GPUCache",
    "GPUPersistentCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "ShaderCache",
    "component_crx_cache",
    "download_cache",
    "extensions_crx_cache",
];
const PAGES: &[&str] = &["*/Cache", "*/Code Cache"];
const FIREFOX: &[&str] = &["*/cache2", "*/startupCache", "*/thumbnails"];
const SAFARI: &[&str] = &[
    "WebKit/NetworkCache",
    "com.apple.Safari/WebKit/NetworkCache",
];

const LINUX: &[AllowedOpening] = &[
    (".config/BraveSoftware", "Brave-Browser", CHROMIUM),
    (".config/BraveSoftware", "Brave-Browser-Beta", CHROMIUM),
    (".config/BraveSoftware", "Brave-Browser-Dev", CHROMIUM),
    (".config/BraveSoftware", "Brave-Browser-Nightly", CHROMIUM),
    (".config/BraveSoftware", "Brave-Origin", CHROMIUM),
    (".config/BraveSoftware", "Brave-Origin-Beta", CHROMIUM),
    (".config/BraveSoftware", "Brave-Origin-Dev", CHROMIUM),
    (".config/BraveSoftware", "Brave-Origin-Nightly", CHROMIUM),
    (".config/chromium", "", CHROMIUM),
    (".config/google-chrome", "", CHROMIUM),
    (".config/google-chrome-beta", "", CHROMIUM),
    (".config/google-chrome-canary", "", CHROMIUM),
    (".config/google-chrome-unstable", "", CHROMIUM),
    (".config/microsoft-edge", "", CHROMIUM),
    (".config/microsoft-edge-beta", "", CHROMIUM),
    (".config/microsoft-edge-canary", "", CHROMIUM),
    (".config/microsoft-edge-dev", "", CHROMIUM),
    (".config/vivaldi", "", CHROMIUM),
    (".config/vivaldi-snapshot", "", CHROMIUM),
    (
        ".var/app/com.brave.Browser",
        "cache/BraveSoftware/Brave-Browser",
        PAGES,
    ),
    (
        ".var/app/com.brave.Browser",
        "config/BraveSoftware/Brave-Browser",
        CHROMIUM,
    ),
    (".var/app/com.google.Chrome", "cache/google-chrome", PAGES),
    (
        ".var/app/com.google.Chrome",
        "config/google-chrome",
        CHROMIUM,
    ),
    (".var/app/com.microsoft.Edge", "cache/microsoft-edge", PAGES),
    (
        ".var/app/com.microsoft.Edge",
        "config/microsoft-edge",
        CHROMIUM,
    ),
    (".var/app/com.vivaldi.Vivaldi", "cache/vivaldi", PAGES),
    (".var/app/com.vivaldi.Vivaldi", "config/vivaldi", CHROMIUM),
    (
        ".var/app/io.gitlab.librewolf-community",
        "cache/librewolf",
        FIREFOX,
    ),
    (".var/app/org.chromium.Chromium", "cache/chromium", PAGES),
    (
        ".var/app/org.chromium.Chromium",
        "config/chromium",
        CHROMIUM,
    ),
    (
        ".var/app/org.mozilla.firefox",
        "cache/mozilla/firefox",
        FIREFOX,
    ),
    ("snap/chromium", "common/chromium", CHROMIUM),
    ("snap/firefox", "common/.cache/mozilla/firefox", FIREFOX),
];

const MACOS: &[AllowedOpening] = &[
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Browser",
        CHROMIUM,
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Browser-Beta",
        CHROMIUM,
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Browser-Dev",
        CHROMIUM,
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Browser-Nightly",
        CHROMIUM,
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Origin",
        CHROMIUM,
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Origin-Beta",
        CHROMIUM,
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Origin-Dev",
        CHROMIUM,
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave-Origin-Nightly",
        CHROMIUM,
    ),
    ("Library/Application Support/Chromium", "", CHROMIUM),
    ("Library/Application Support/Google/Chrome", "", CHROMIUM),
    (
        "Library/Application Support/Google/Chrome Beta",
        "",
        CHROMIUM,
    ),
    (
        "Library/Application Support/Google/Chrome Canary",
        "",
        CHROMIUM,
    ),
    (
        "Library/Application Support/Google/Chrome Dev",
        "",
        CHROMIUM,
    ),
    ("Library/Application Support/Microsoft Edge", "", CHROMIUM),
    (
        "Library/Application Support/Microsoft Edge Beta",
        "",
        CHROMIUM,
    ),
    (
        "Library/Application Support/Microsoft Edge Canary",
        "",
        CHROMIUM,
    ),
    (
        "Library/Application Support/Microsoft Edge Dev",
        "",
        CHROMIUM,
    ),
    ("Library/Application Support/Vivaldi", "", CHROMIUM),
    ("Library/Application Support/Vivaldi Snapshot", "", CHROMIUM),
    (
        "Library/Containers/com.apple.Safari",
        "Data/Library/Caches",
        SAFARI,
    ),
];

const WINDOWS: &[AllowedOpening] = &[
    (
        "AppData/Local/BraveSoftware",
        "Brave-Browser/User Data",
        CHROMIUM,
    ),
    (
        "AppData/Local/BraveSoftware",
        "Brave-Browser-Beta/User Data",
        CHROMIUM,
    ),
    (
        "AppData/Local/BraveSoftware",
        "Brave-Browser-Dev/User Data",
        CHROMIUM,
    ),
    (
        "AppData/Local/BraveSoftware",
        "Brave-Browser-Nightly/User Data",
        CHROMIUM,
    ),
    (
        "AppData/Local/BraveSoftware",
        "Brave-Origin/User Data",
        CHROMIUM,
    ),
    (
        "AppData/Local/BraveSoftware",
        "Brave-Origin-Beta/User Data",
        CHROMIUM,
    ),
    (
        "AppData/Local/BraveSoftware",
        "Brave-Origin-Dev/User Data",
        CHROMIUM,
    ),
    (
        "AppData/Local/BraveSoftware",
        "Brave-Origin-Nightly/User Data",
        CHROMIUM,
    ),
    ("AppData/Local/Chromium/User Data", "", CHROMIUM),
    ("AppData/Local/Google/Chrome/User Data", "", CHROMIUM),
    ("AppData/Local/Google/Chrome Beta/User Data", "", CHROMIUM),
    ("AppData/Local/Google/Chrome Dev/User Data", "", CHROMIUM),
    ("AppData/Local/Google/Chrome SxS/User Data", "", CHROMIUM),
    ("AppData/Local/Microsoft/Edge/User Data", "", CHROMIUM),
    ("AppData/Local/Microsoft/Edge Beta/User Data", "", CHROMIUM),
    ("AppData/Local/Microsoft/Edge Dev/User Data", "", CHROMIUM),
    ("AppData/Local/Microsoft/Edge SxS/User Data", "", CHROMIUM),
    ("AppData/Local/Vivaldi/User Data", "", CHROMIUM),
    (
        "AppData/Local/Packages/Mozilla.Firefox_n80bbvh6b1yt2",
        "LocalCache/Local/Mozilla/Firefox/Profiles",
        FIREFOX,
    ),
];

const SYSTEMS: [(System, &[AllowedOpening]); 3] = [
    (System::Linux, LINUX),
    (System::MacOs, MACOS),
    (System::Windows, WINDOWS),
];

#[test]
fn the_table_opens_what_is_written_here_by_hand_and_nothing_else() {
    for (system, allowed) in SYSTEMS {
        let rows = list_profile_caches(system).iter();
        let mut found: Vec<AllowedOpening> = rows
            .map(|row| (row.profiles, row.folder, row.caches))
            .collect();
        let mut allowed = allowed.to_vec();
        found.sort_unstable();
        allowed.sort_unstable();
        assert_eq!(found, allowed, "{system:?}");
    }
}
