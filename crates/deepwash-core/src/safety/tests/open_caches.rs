use std::path::Path;

use super::fixtures::{choose_home, plan_protection};
use super::random_paths::RandomNumbers;
use crate::model::Method;
use crate::safety::protected::ProtectedPaths;
use crate::safety::protected::profile_caches::{ANY_PROFILE, ProfileCaches, list_profile_caches};
use crate::safety::protected::tables::Tables;
use crate::safety::spelling::check_spelling;
use crate::safety::system::System;

const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];
const ROUNDS: usize = 20_000;

const NAMES_NEVER_OPENED: [&str; 45] = [
    "Accounts",
    "BackgroundFetch",
    "Bookmarks",
    "CacheStorage",
    "Cookies",
    "Crash Reports",
    "Crashpad",
    "Extension State",
    "Extensions",
    "Favicons",
    "File System",
    "FileSystem",
    "History",
    "IndexedDB",
    "Local Extension Settings",
    "Local State",
    "Local Storage",
    "Login Data",
    "Login Data For Account",
    "Managed Extension Settings",
    "Network",
    "Partitions",
    "Preferences",
    "ScriptCache",
    "Secure Preferences",
    "Service Worker",
    "ServiceWorkers",
    "Session Storage",
    "Sessions",
    "Snapshots",
    "Storage",
    "Sync Data",
    "Sync Extension Settings",
    "Top Sites",
    "Web Applications",
    "Web Data",
    "WebStorage",
    "WebsiteData",
    "cookies.sqlite",
    "databases",
    "key4.db",
    "logins.json",
    "optimization_guide_model_store",
    "places.sqlite",
    "storage",
];

pub fn list_protected_rows(system: System) -> Vec<&'static str> {
    Tables::of(system).list_home_subtrees()
}

pub fn list_openings(system: System) -> impl Iterator<Item = (&'static ProfileCaches, String)> {
    let rows = list_profile_caches(system).iter();
    rows.flat_map(|caches| {
        let openings = caches.write_openings();
        openings.map(move |opening| (caches, opening))
    })
}

pub fn choose_profiles(opening: &str) -> &'static [&'static str] {
    if ["/mozilla/", "/Mozilla/", "/librewolf/"]
        .iter()
        .any(|folder| opening.contains(folder))
    {
        &[
            "a1b2c3d4.default",
            "zzzzzzzz.default-release",
            "00000000.My work",
        ]
    } else {
        &[
            "Default",
            "Profile 1",
            "Profile 120",
            "Guest Profile",
            "System Profile",
        ]
    }
}

pub fn protect_made_up_home(system: System) -> impl Fn(&str, Method) -> Option<String> {
    let protection = plan_protection(system, choose_home(system));
    move |below_home, method| {
        let path = format!("{}/{below_home}", choose_home(system));
        let refusal = protection.check_path_for(Path::new(&path), method).err()?;
        Some(refusal.to_string())
    }
}

fn is_open(protection: &ProtectedPaths, system: System, below_home: &str) -> bool {
    let path = format!("{}/{below_home}", choose_home(system));
    let path = Path::new(&path);
    check_spelling(system, path).is_ok() && protection.check_path(path).is_ok()
}

fn list_neighbours(row: &str, cache: &str) -> Vec<String> {
    let (folder, name) = cache.rsplit_once('/').unwrap();
    let below_row = folder.strip_prefix(row).unwrap();
    let mut neighbours = vec![
        folder.to_string(),
        format!("{cache}X"),
        format!("{cache} 2"),
        format!("{folder}/x{name}"),
        format!("{folder}/x/{name}"),
        format!("{folder}/Cookies"),
        format!("{folder}/{}", name.to_uppercase()),
        format!("{cache}/.."),
        format!("{cache}/.ssh"),
    ];
    if !below_row.is_empty() {
        neighbours.push(format!("{row}{}/{name}", below_row.to_uppercase()));
        neighbours.push(format!("{row}/x{below_row}/{name}"));
    }
    neighbours
}

#[test]
fn an_opening_covers_the_cache_and_what_is_inside_and_nothing_around_it() {
    for system in SYSTEMS {
        let protection = plan_protection(system, choose_home(system));
        for (caches, opening) in list_openings(system) {
            for profile in choose_profiles(&opening) {
                let cache = opening.replace(ANY_PROFILE, profile);
                for open in [&cache, &format!("{cache}/deep/inside")] {
                    assert!(is_open(&protection, system, open), "{system:?} {open}");
                }
                for closed in list_neighbours(caches.profiles, &cache) {
                    let is_closed = !is_open(&protection, system, &closed);
                    assert!(is_closed, "{system:?} {closed}");
                }
            }
        }
    }
}

#[test]
fn every_opening_stays_closed_in_the_home_of_another_person() {
    for system in SYSTEMS {
        let home = choose_home(system);
        let other_home = format!("{}other", home.strip_suffix("me").unwrap());
        let protection = plan_protection(system, home);
        for (_, opening) in list_openings(system) {
            let cache = opening.replace(ANY_PROFILE, choose_profiles(&opening)[0]);
            let path = format!("{other_home}/{cache}");
            assert!(protection.check_path(Path::new(&path)).is_err(), "{path}");
        }
    }
}

#[test]
fn an_opening_belongs_to_a_protected_row_of_its_system() {
    for system in SYSTEMS {
        let rows = Tables::of(system).home_subtrees;
        for caches in list_profile_caches(system) {
            assert!(rows.contains(&caches.profiles), "{system:?} {caches:?}");
        }
    }
}

#[test]
fn an_opening_never_names_what_a_person_would_lose() {
    for system in SYSTEMS {
        for (_, opening) in list_openings(system) {
            for name in opening.split('/') {
                let mut refused = NAMES_NEVER_OPENED.iter();
                let is_refused = refused.any(|refused| refused.eq_ignore_ascii_case(name));
                assert!(!is_refused, "{system:?} {opening}");
            }
            assert!(!opening.to_lowercase().contains("opera"), "{opening}");
        }
    }
}

#[test]
fn a_wildcard_is_a_whole_name_directly_above_the_cache() {
    for system in SYSTEMS {
        for (caches, opening) in list_openings(system) {
            let cache = opening.rsplit('/').next().unwrap();
            let above_the_cache = opening.strip_suffix(cache).unwrap();
            let fixed_part = above_the_cache
                .strip_suffix(&format!("{ANY_PROFILE}/"))
                .unwrap_or(above_the_cache);
            assert!(!cache.contains(ANY_PROFILE), "{opening}");
            assert!(!fixed_part.contains(ANY_PROFILE), "{opening}");
            assert!(fixed_part.starts_with(caches.profiles), "{opening}");
        }
    }
}

fn build_path_in_a_row(numbers: &mut RandomNumbers, system: System) -> String {
    let mut names = vec![
        "Default",
        "Default",
        "Profile 1",
        "a1b2c3d4.default",
        "default",
        "cache",
        "CACHE2",
        "Extensions",
        "config",
        "common",
        "x",
    ];
    names.extend(NAMES_NEVER_OPENED);
    let rows = list_profile_caches(system);
    let caches = &rows[numbers.draw_below(rows.len())];
    for cache in caches.caches {
        names.extend([cache.rsplit('/').next().unwrap(); 4]);
    }
    let mut path = caches.profiles.to_string();
    if !caches.folder.is_empty() && numbers.draw_below(4) > 0 {
        path = caches.write_folder();
    }
    for _ in 0..numbers.draw_below(5) {
        path = format!("{path}/{}", numbers.pick(&names));
    }
    path
}

#[test]
fn a_path_let_through_inside_a_browser_row_always_names_a_cache_below_known_folders() {
    for system in SYSTEMS {
        let protection = plan_protection(system, choose_home(system));
        let mut numbers = RandomNumbers::start_from(23);
        let mut open_paths = 0;
        for _ in 0..ROUNDS {
            let path = build_path_in_a_row(&mut numbers, system);
            if !is_open(&protection, system, &path) {
                continue;
            }
            open_paths += 1;
            let is_explained = list_openings(system).any(|(_, opening)| {
                let mut profiles = choose_profiles(&opening).iter();
                profiles.any(|profile| {
                    let cache = opening.replace(ANY_PROFILE, profile);
                    path == cache || path.starts_with(&format!("{cache}/"))
                })
            });
            assert!(is_explained, "{system:?} {path}");
        }
        assert!(open_paths > ROUNDS / 50, "{system:?} {open_paths}");
    }
}
