use super::{Folder, check_each, open_home};
use crate::safety::System;
use crate::safety::tests::browser_names::{
    FILES_OF_A_CHROMIUM_PROFILE, FILES_OF_A_FIREFOX_PROFILE,
};

type Profiles = (System, &'static [&'static str]);

const CHROMIUM_CACHES: [&str; 5] = [
    "Default/Cache",
    "Default/GPUCache",
    "Profile 1/Code Cache",
    "ShaderCache",
    "component_crx_cache",
];
const CHROMIUM_PROFILES: [Profiles; 3] = [
    (
        System::Linux,
        &[
            ".config/BraveSoftware/Brave-Browser",
            ".config/BraveSoftware/Brave-Browser-Nightly",
            ".config/BraveSoftware/Brave-Origin",
            ".config/chromium",
            ".config/microsoft-edge",
            ".config/microsoft-edge-canary",
            ".config/vivaldi",
            ".config/vivaldi-snapshot",
            ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser",
            ".var/app/com.microsoft.Edge/config/microsoft-edge",
            ".var/app/com.vivaldi.Vivaldi/config/vivaldi",
            ".var/app/org.chromium.Chromium/config/chromium",
            "snap/chromium/common/chromium",
        ],
    ),
    (
        System::MacOs,
        &[
            "Library/Application Support/BraveSoftware/Brave-Browser",
            "Library/Application Support/BraveSoftware/Brave-Origin-Beta",
            "Library/Application Support/Chromium",
            "Library/Application Support/Microsoft Edge",
            "Library/Application Support/Microsoft Edge Canary",
            "Library/Application Support/Vivaldi",
            "Library/Application Support/Vivaldi Snapshot",
        ],
    ),
    (
        System::Windows,
        &[
            "AppData/Local/BraveSoftware/Brave-Browser/User Data",
            "AppData/Local/BraveSoftware/Brave-Origin-Dev/User Data",
            "AppData/Local/Chromium/User Data",
            "AppData/Local/Microsoft/Edge SxS/User Data",
            "AppData/Local/Microsoft/Edge/User Data",
            "AppData/Local/Vivaldi/User Data",
        ],
    ),
];
const PAGES_OF_CHROMIUM: [(System, &str); 7] = [
    (System::Linux, ".cache/BraveSoftware/Brave-Browser"),
    (System::Linux, ".cache/chromium"),
    (System::Linux, ".cache/microsoft-edge"),
    (System::Linux, ".cache/vivaldi"),
    (System::MacOs, "Library/Caches/BraveSoftware/Brave-Browser"),
    (System::MacOs, "Library/Caches/Microsoft Edge"),
    (System::MacOs, "Library/Caches/Vivaldi"),
];
const FIREFOX_CACHES: [&str; 2] = ["a1b2c3d4.default/cache2", "a1b2c3d4.default/startupCache"];
const FIREFOX_PROFILES: [Profiles; 3] = [
    (
        System::Linux,
        &[
            ".cache/librewolf",
            ".cache/mozilla/firefox",
            ".var/app/io.gitlab.librewolf-community/cache/librewolf",
            ".var/app/org.mozilla.firefox/cache/mozilla/firefox",
            "snap/firefox/common/.cache/mozilla/firefox",
        ],
    ),
    (
        System::MacOs,
        &[
            "Library/Caches/Firefox/Profiles",
            "Library/Caches/librewolf/Profiles",
        ],
    ),
    (
        System::Windows,
        &[
            "AppData/Local/Mozilla/Firefox/Profiles",
            "AppData/Local/librewolf/Profiles",
        ],
    ),
];
const ROOTS_OF_FIREFOX: [Profiles; 3] = [
    (
        System::Linux,
        &[
            ".config/librewolf/librewolf",
            ".config/mozilla/firefox",
            ".librewolf",
            ".mozilla/firefox",
            ".var/app/io.gitlab.librewolf-community/.librewolf",
            ".var/app/org.mozilla.firefox/.mozilla/firefox",
            "snap/firefox/common/.mozilla/firefox",
        ],
    ),
    (
        System::MacOs,
        &[
            "Library/Application Support/Firefox/Profiles",
            "Library/Application Support/librewolf/Profiles",
        ],
    ),
    (
        System::Windows,
        &[
            "AppData/Roaming/Mozilla/Firefox/Profiles",
            "AppData/Roaming/librewolf/Profiles",
        ],
    ),
];
const WEBKIT: Folder = Folder {
    caches: &[".cache/epiphany/WebKitCache"],
    stays: &[
        ".cache/epiphany/CacheStorage/site/entry",
        ".cache/epiphany/adblock/filters",
        ".cache/org.gnome.Epiphany.WebApp_1a2b/WebKitCache/entry",
        ".cache/other-program/WebKitCache/entry",
        ".local/share/epiphany/bookmarks.gvdb",
        ".local/share/epiphany/ephy-history.db",
        ".local/share/epiphany/session_state.xml",
    ],
};
const SAFARI: Folder = Folder {
    caches: &[],
    stays: &[
        "Library/Containers/com.apple.Safari/Data/Library/Caches/WebKit/CacheStorage/site/entry",
        "Library/Containers/com.apple.Safari/Data/Library/Caches/WebKit/NetworkCache/entry",
        "Library/Safari/History.db",
    ],
};

fn check_profiles(system: System, folders: &[&str], data: &[&str], profile: &str, caches: &[&str]) {
    let home = open_home(system);
    let mut expected = Vec::new();
    for folder in folders {
        for file in data {
            home.write(&format!("{folder}/{file}"));
            home.write(&format!("{folder}/{profile}/{file}"));
        }
        for cache in caches {
            home.write(&format!("{folder}/{cache}/entry"));
            expected.push(format!("{folder}/{cache}"));
        }
    }
    expected.sort_unstable();
    assert_eq!(home.list_found(), expected, "{system:?}");
}

#[test]
fn a_browser_loses_no_session() {
    for (system, folders) in CHROMIUM_PROFILES {
        let data = FILES_OF_A_CHROMIUM_PROFILE;
        check_profiles(system, folders, data, "Default", &CHROMIUM_CACHES);
    }
    for (system, folder) in PAGES_OF_CHROMIUM {
        let data = FILES_OF_A_CHROMIUM_PROFILE;
        let caches = ["Default/Cache", "Default/Code Cache"];
        check_profiles(system, &[folder], data, "Default", &caches);
    }
    for (system, folders) in FIREFOX_PROFILES {
        let data = FILES_OF_A_FIREFOX_PROFILE;
        check_profiles(system, folders, data, "a1b2c3d4.default", &FIREFOX_CACHES);
    }
    for (system, folders) in ROOTS_OF_FIREFOX {
        let data = [FILES_OF_A_FIREFOX_PROFILE, &["cache2/entry"]].concat();
        check_profiles(system, folders, &data, "a1b2c3d4.default", &[]);
    }
    check_each(&[System::Linux], &[WEBKIT]);
    check_each(&[System::MacOs], &[SAFARI]);
}
