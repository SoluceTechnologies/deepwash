use std::collections::BTreeSet;

use super::LEFT_OUT;
use super::templates::{APPLICATIONS, list_paths, write_application};
use crate::rules::files::FILES;
use crate::rules::{Rule, RuleBook, Start};
use crate::safety::System;
use crate::safety::tests::open_caches::{list_openings, list_protected_rows};

const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];
const CHROMIUM_USER_DATA: [&str; 12] = [
    "*/Cache",
    "*/Code Cache",
    "*/GPUCache",
    "*/DawnWebGPUCache",
    "*/DawnGraphiteCache",
    "ShaderCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "GPUPersistentCache",
    "component_crx_cache",
    "extensions_crx_cache",
    "download_cache",
];
const CHROMIUM_CACHE_ROOT: [&str; 2] = ["*/Cache", "*/Code Cache"];
const ELECTRON_USER_DATA: [&str; 9] = [
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnWebGPUCache",
    "DawnGraphiteCache",
    "ShaderCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "GPUPersistentCache",
];

fn find_rule(id: &str) -> &'static Rule {
    let book = RuleBook::load().unwrap_or_else(|error| panic!("{error}"));
    book.find(id).unwrap_or_else(|| panic!("no rule {id}"))
}

fn expect_paths(id: &str, groups: &[(&[&str], &[&str])]) {
    let expected: Vec<String> = groups
        .iter()
        .flat_map(|(folders, caches)| folders.iter().map(move |folder| (folder, caches)))
        .flat_map(|(folder, caches)| caches.iter().map(move |cache| format!("{folder}/{cache}")))
        .collect();
    let mut found = list_paths(find_rule(id));
    let mut expected = expected;
    found.sort_unstable();
    expected.sort_unstable();
    assert_eq!(found, expected, "{id}");
}

#[test]
fn google_chrome_gives_its_caches_in_every_channel_with_a_protected_row() {
    let user_data = [
        "~/.config/google-chrome",
        "~/.config/google-chrome-beta",
        "~/.config/google-chrome-unstable",
        "~/.config/google-chrome-canary",
        "~/.var/app/com.google.Chrome/config/google-chrome",
        "~/Library/Application Support/Google/Chrome",
        "~/Library/Application Support/Google/Chrome Beta",
        "~/Library/Application Support/Google/Chrome Dev",
        "~/Library/Application Support/Google/Chrome Canary",
        "%LOCALAPPDATA%/Google/Chrome/User Data",
        "%LOCALAPPDATA%/Google/Chrome Beta/User Data",
        "%LOCALAPPDATA%/Google/Chrome Dev/User Data",
        "%LOCALAPPDATA%/Google/Chrome SxS/User Data",
    ];
    let cache_root = [
        "~/.cache/google-chrome",
        "~/.cache/google-chrome-beta",
        "~/.cache/google-chrome-unstable",
        "~/.cache/google-chrome-canary",
        "~/.var/app/com.google.Chrome/cache/google-chrome",
        "~/Library/Caches/Google/Chrome",
        "~/Library/Caches/Google/Chrome Beta",
        "~/Library/Caches/Google/Chrome Dev",
        "~/Library/Caches/Google/Chrome Canary",
    ];
    expect_paths(
        "chrome-cache",
        &[
            (&user_data, &CHROMIUM_USER_DATA),
            (&cache_root, &CHROMIUM_CACHE_ROOT),
        ],
    );
}

#[test]
fn slack_and_the_editors_give_only_the_folders_of_electron() {
    let slack = [
        "~/.config/Slack",
        "~/.var/app/com.slack.Slack/config/Slack",
        "~/snap/slack/*/.config/Slack",
        "~/Library/Application Support/Slack",
        "~/Library/Containers/com.tinyspeck.slackmacgap/Data/Library/Application Support/Slack",
        "%APPDATA%/Slack",
        "%LOCALAPPDATA%/Packages/91750D7E.Slack_8she8kybcnzg4/LocalCache/Roaming/Slack",
        "%LOCALAPPDATA%/Packages/com.tinyspeck.slackdesktop_8yrtsj140pw4g/LocalCache/Roaming/Slack",
    ];
    expect_paths("slack-cache", &[(&slack, &ELECTRON_USER_DATA)]);
    let code = [
        "~/.config/Code",
        "~/Library/Application Support/Code",
        "%APPDATA%/Code",
    ];
    expect_paths("vscode-cache", &[(&code, &ELECTRON_USER_DATA)]);
    let codium = [
        "~/.config/VSCodium",
        "~/Library/Application Support/VSCodium",
        "%APPDATA%/VSCodium",
    ];
    expect_paths("vscodium-cache", &[(&codium, &ELECTRON_USER_DATA)]);
}

fn list_places_below_home(rule: &Rule, system: System) -> BTreeSet<String> {
    let places = rule.places.iter().filter(|place| place.system == system);
    let below_home = places.map(|place| {
        let path = place.pattern.to_string();
        let (_, below) = path.split_once('/').unwrap();
        match place.pattern.start() {
            Start::LocalAppData => format!("AppData/Local/{below}"),
            Start::RoamingAppData => format!("AppData/Roaming/{below}"),
            _ => below.to_string(),
        }
    });
    below_home.collect()
}

fn is_inside(path: &str, row: &str) -> bool {
    path.strip_prefix(row)
        .is_some_and(|below| below.starts_with('/'))
}

#[test]
fn every_chromium_place_is_open_in_the_gate() {
    for id in [
        "brave-cache",
        "chrome-cache",
        "chromium-cache",
        "edge-cache",
        "vivaldi-cache",
    ] {
        for system in SYSTEMS {
            check_that_the_rule_and_the_openings_agree(id, system);
        }
    }
}

fn check_that_the_rule_and_the_openings_agree(id: &str, system: System) {
    let places = list_places_below_home(find_rule(id), system);
    let rows = list_protected_rows(system).into_iter();
    let rows: Vec<&str> = rows
        .filter(|row| places.iter().any(|place| is_inside(place, row)))
        .collect();
    let protected = places.iter().filter(|place| {
        let mut rows = rows.iter();
        rows.any(|row| is_inside(place, row))
    });
    let protected: BTreeSet<String> = protected.cloned().collect();
    let openings = list_openings(system).filter(|(row, _)| rows.contains(&row.profiles));
    let openings: BTreeSet<String> = openings.map(|(_, opening)| opening).collect();
    assert!(!rows.is_empty(), "{system:?} {id}");
    assert_eq!(protected, openings, "{system:?} {id}");
}

fn is_of_a_browser(place: &str) -> bool {
    place.ends_with("/component_crx_cache")
}

fn list_closed_places(book: &RuleBook) -> Vec<String> {
    let mut closed = Vec::new();
    for system in SYSTEMS {
        let openings: BTreeSet<String> =
            list_openings(system).map(|(_, opening)| opening).collect();
        let rows = list_protected_rows(system);
        for rule in book.iterate_for(system) {
            let places = list_places_below_home(rule, system).into_iter();
            let places = places.filter(|place| {
                let needs_an_opening =
                    is_of_a_browser(place) || rows.iter().any(|row| is_inside(place, row));
                needs_an_opening && !openings.contains(place)
            });
            closed.extend(places.map(|place| format!("{system:?} {}: {place}", rule.id)));
        }
    }
    closed
}

#[test]
fn no_rule_of_the_book_has_a_place_that_the_gate_keeps_closed() {
    let book = RuleBook::load().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(list_closed_places(book), Vec::<String>::new());
}

#[test]
fn a_browser_that_no_protected_profile_knows_is_found() {
    let mut files = FILES.iter();
    let templates = files.find(|(name, _)| *name == "rules/templates.toml");
    for (system, folder) in [
        ("macos", "~/Library/Application Support/Google"),
        ("windows", "%LOCALAPPDATA%/Google/Chrome"),
        ("linux", "~/.config/thorium"),
        ("linux", "~/.cache/google-chrome"),
        ("linux", "~/.config/opera"),
    ] {
        let key = format!("user_data.{system}");
        let folders = format!("['{folder}']");
        let application = write_application(&[
            ("template", "'chromium'"),
            ("user_data.linux", LEFT_OUT),
            ("cache_root.linux", LEFT_OUT),
            (&key, &folders),
        ]);
        let book = RuleBook::read(&[*templates.unwrap(), (APPLICATIONS, &application)]);
        let book = book.unwrap_or_else(|error| panic!("{folder}: {error}"));
        assert!(!list_closed_places(&book).is_empty(), "{folder}");
    }
}
