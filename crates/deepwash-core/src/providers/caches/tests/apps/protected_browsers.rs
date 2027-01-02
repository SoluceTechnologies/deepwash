use std::collections::BTreeSet;

use super::SYSTEMS;
use crate::model::Method;
use crate::rules::{Family, RuleBook};
use crate::safety::System;
use crate::safety::tests::open_caches::protect_made_up_home;

const PROFILES: [(&str, System, &[&str]); 22] = [
    (
        "brave-cache",
        System::Linux,
        &[".config/BraveSoftware", ".var/app/com.brave.Browser"],
    ),
    (
        "brave-cache",
        System::MacOs,
        &["Library/Application Support/BraveSoftware"],
    ),
    (
        "brave-cache",
        System::Windows,
        &["AppData/Local/BraveSoftware"],
    ),
    (
        "chrome-cache",
        System::Linux,
        &[".config/google-chrome", ".var/app/com.google.Chrome"],
    ),
    (
        "chrome-cache",
        System::MacOs,
        &["Library/Application Support/Google/Chrome"],
    ),
    (
        "chrome-cache",
        System::Windows,
        &["AppData/Local/Google/Chrome/User Data"],
    ),
    (
        "chromium-cache",
        System::Linux,
        &[
            ".config/chromium",
            ".var/app/org.chromium.Chromium",
            "snap/chromium",
        ],
    ),
    (
        "chromium-cache",
        System::MacOs,
        &["Library/Application Support/Chromium"],
    ),
    (
        "chromium-cache",
        System::Windows,
        &["AppData/Local/Chromium/User Data"],
    ),
    (
        "edge-cache",
        System::Linux,
        &[
            ".config/microsoft-edge",
            ".config/microsoft-edge-beta",
            ".config/microsoft-edge-canary",
            ".config/microsoft-edge-dev",
            ".var/app/com.microsoft.Edge",
        ],
    ),
    (
        "edge-cache",
        System::MacOs,
        &["Library/Application Support/Microsoft Edge"],
    ),
    (
        "edge-cache",
        System::Windows,
        &["AppData/Local/Microsoft/Edge/User Data"],
    ),
    (
        "firefox-cache",
        System::Linux,
        &[
            ".config/mozilla",
            ".mozilla",
            ".var/app/org.mozilla.firefox",
            "snap/firefox",
        ],
    ),
    (
        "firefox-cache",
        System::MacOs,
        &["Library/Application Support/Firefox"],
    ),
    (
        "firefox-cache",
        System::Windows,
        &["AppData/Roaming/Mozilla/Firefox"],
    ),
    (
        "librewolf-cache",
        System::Linux,
        &[
            ".config/librewolf",
            ".librewolf",
            ".var/app/io.gitlab.librewolf-community",
        ],
    ),
    (
        "librewolf-cache",
        System::MacOs,
        &["Library/Application Support/librewolf"],
    ),
    (
        "librewolf-cache",
        System::Windows,
        &["AppData/Roaming/librewolf"],
    ),
    (
        "vivaldi-cache",
        System::Linux,
        &[
            ".config/vivaldi",
            ".config/vivaldi-snapshot",
            ".var/app/com.vivaldi.Vivaldi",
        ],
    ),
    (
        "vivaldi-cache",
        System::MacOs,
        &[
            "Library/Application Support/Vivaldi",
            "Library/Application Support/Vivaldi Snapshot",
        ],
    ),
    (
        "vivaldi-cache",
        System::Windows,
        &["AppData/Local/Vivaldi/User Data"],
    ),
    (
        "webkit-cache",
        System::Linux,
        &[".local/share/epiphany", ".var/app/org.gnome.Epiphany"],
    ),
];

#[test]
fn a_new_browser_row_needs_its_protected_row() {
    let book = RuleBook::load().unwrap_or_else(|error| panic!("{error}"));
    for system in SYSTEMS {
        let explain = protect_made_up_home(system);
        let known = PROFILES.iter().filter(|(_, of, _)| *of == system);
        for (id, _, profiles) in known.clone() {
            for profile in *profiles {
                assert!(
                    explain(profile, Method::Delete).is_some(),
                    "{system:?} {id}: no protected row holds {profile}"
                );
            }
        }
        let rules = book.iterate_for(system);
        let rules = rules.filter(|rule| rule.family == Family::Browsers);
        let found: BTreeSet<&str> = rules.map(|rule| rule.id.as_str()).collect();
        let known: BTreeSet<&str> = known.map(|(id, _, _)| *id).collect();
        assert_eq!(found, known, "{system:?}: name the profile of each browser");
    }
}
