use std::fs;
use std::path::PathBuf;

use super::fixtures::{TOOL, Workshop, explain_skip, find_detail};
use crate::model::{CancelToken, Item, Plan, ProviderError, Risk, Selection, State};
use crate::platform::questions::WatchedPlace;
use crate::platform::resolve_path;
use crate::providers::caches::is_unknown_folder;
use crate::providers::caches::unknown_folders::SMALLEST_UNKNOWN_FOLDER;
use crate::rules::RuleBook;
use crate::safety::System;
use crate::safety::tests::fixtures::{
    create_mount_table, create_mount_table_with_servers, link_to_folder,
};

const SMALLEST: u64 = 50_000;
const LARGE: usize = 200_000;
const CACHES: [(System, &str); 3] = [
    (System::Linux, ".cache/unheard-of"),
    (System::MacOs, "Library/Caches/org.example.unheard-of"),
    (System::Windows, "AppData/Local/Unheard-of/cache"),
];
const MODELS: [(System, &str); 3] = [
    (System::Linux, ".config/google-chrome/OptGuideOnDeviceModel"),
    (
        System::MacOs,
        "Library/Application Support/Google/Chrome/OptGuideOnDeviceModel",
    ),
    (
        System::Windows,
        "AppData/Local/Google/Chrome/User Data/OptGuideOnDeviceModel",
    ),
];

fn open_home(system: System) -> Workshop {
    let mut home = Workshop::with_book(RuleBook::load().unwrap(), system);
    home.smallest_unknown_folder = SMALLEST;
    home
}

fn open_home_with(rules: &[(&str, &str)]) -> Workshop {
    let mut home = Workshop::new(rules);
    home.smallest_unknown_folder = SMALLEST;
    home
}

fn fill(home: &Workshop, folder: &str) -> PathBuf {
    let file = home.write(&format!("{folder}/deep/entry"));
    fs::write(file, vec![1; LARGE]).unwrap();
    home.path(folder)
}

fn list_reported(plan: &Plan) -> Vec<&Item> {
    let items = plan.items.iter();
    items.filter(|item| is_unknown_folder(item)).collect()
}

fn check_that_nothing_is_reported(home: &Workshop) {
    let plan = home.scan();
    assert!(list_reported(&plan).is_empty(), "{:?}", plan.items);
}

#[test]
fn an_unknown_cache_folder_above_100_mb_is_reported_and_cannot_be_ticked() {
    for (system, folder) in CACHES {
        let mut home = open_home(system);
        let path = fill(&home, folder);
        let plan = home.scan();
        let item = home.find(&plan, folder);
        assert_eq!(plan.items.len(), 1);
        assert!(is_unknown_folder(&item));
        assert!(explain_skip(&item).contains("no cleanup rule knows"));
        assert!(explain_skip(&item).contains("by hand"));
        assert_eq!((item.risk, item.preselected), (Risk::Data, false));
        assert!(item.size.known_bytes() >= LARGE as u64, "{item:?}");
        assert_eq!(item.id, path.to_str().unwrap());
        let mut selection = Selection::preselected(&plan);
        assert!(!selection.holds(&item));
        assert!(selection.toggle(&plan, &item.id).is_err());
        let available = Item {
            state: State::Available,
            ..item
        };
        home.refuse(&available, "no cleanup rule offers it");
        home.smallest_unknown_folder = SMALLEST_UNKNOWN_FOLDER;
        assert!(home.scan().items.is_empty(), "{folder}");
    }
    assert_eq!(SMALLEST_UNKNOWN_FOLDER, 100_000_000);
}

#[test]
fn a_folder_that_holds_a_mounted_one_is_not_reported() {
    let mut home = open_home(System::Linux);
    fill(&home, ".cache/strange");
    assert_eq!(home.scan().items.len(), 1);
    home.mounts = create_mount_table(&[home.path(".cache/strange/disk")]);
    check_that_nothing_is_reported(&home);
}

#[test]
fn a_large_folder_on_a_server_is_neither_reported_nor_asked() {
    let places = [
        (System::Linux, ".cache/strange", ".cache/strange"),
        (System::Linux, ".cache/strange", ".cache"),
        (
            System::Windows,
            "AppData/Local/Strange/cache",
            "AppData/Local/Strange/cache",
        ),
    ];
    for (system, folder, server) in places {
        let mut home = open_home(system);
        fill(&home, folder);
        assert_eq!(home.scan().items.len(), 1);
        let server = home.path(server);
        home.mounts = create_mount_table_with_servers(std::slice::from_ref(&server));
        let watched = WatchedPlace::start(&server);
        check_that_nothing_is_reported(&home);
        watched.assert_never_asked();
    }
}

#[test]
fn the_folder_of_deepwash_is_not_reported() {
    let home = open_home(System::Linux);
    fill(&home, ".cache/deepwash");
    check_that_nothing_is_reported(&home);
}

#[test]
fn a_folder_that_holds_a_known_place_is_not_reported() {
    for system in [System::Linux, System::MacOs, System::Windows] {
        for folder in match system {
            System::Linux => [".cache/paru", ".cache/uv", ".cache/google-chrome"],
            System::MacOs => [
                "Library/Caches/Yarn",
                "Library/Caches/pip",
                "Library/Caches/Google",
            ],
            System::Windows => [
                "AppData/Local/uv/cache",
                "AppData/Local/Unity/cache",
                "AppData/Local/Temp/cache",
            ],
        } {
            let home = open_home(system);
            fill(&home, folder);
            check_that_nothing_is_reported(&home);
        }
    }
}

#[test]
fn a_folder_that_lies_in_a_known_place_or_is_opposite_a_wildcard_is_not_reported() {
    let home = open_home_with(&[
        ("deep", "paths.linux = ['~/.cache/one/*/pages/*/x']"),
        ("around", "paths.linux = ['~/.cache/two']"),
    ]);
    fill(&home, ".cache/one");
    check_that_nothing_is_reported(&home);
    fill(&home, ".cache/other");
    assert_eq!(home.list_found(), [".cache/other"]);
}

#[test]
fn a_folder_that_a_variable_gives_to_a_rule_is_not_reported() {
    let moved = "paths.linux = ['~/.tool/_pages']\n\
        moved_by = { variable = 'TOOL_HOME', replaces = { linux = '~/.tool' } }";
    let mut home = open_home_with(&[("tool", moved)]);
    fill(&home, ".cache/moved");
    assert_eq!(list_reported(&home.scan()).len(), 1);
    home.set_variable("TOOL_HOME", home.path(".cache/moved"));
    check_that_nothing_is_reported(&home);
}

#[test]
fn settings_and_data_that_a_variable_puts_there_are_not_reported() {
    let mut home = open_home_with(&[("tool", TOOL)]);
    fill(&home, ".cache/mine/settings");
    for folder in [".cache/mine", ".cache/mine/settings"] {
        home.set_variable("XDG_CONFIG_HOME", home.path(folder));
        check_that_nothing_is_reported(&home);
    }
}

#[test]
fn the_caches_in_a_moved_folder_inside_the_home_are_reported() {
    let mut home = open_home_with(&[("tool", TOOL)]);
    fill(&home, ".own/unheard-of");
    home.set_variable("XDG_CACHE_HOME", home.path(".own"));
    assert_eq!(home.list_found(), [".own/unheard-of"]);
    let outside = home.outside("elsewhere");
    fs::rename(home.path(".own"), &outside).unwrap();
    home.set_variable("XDG_CACHE_HOME", outside);
    check_that_nothing_is_reported(&home);
}

#[test]
fn a_link_and_a_file_are_not_reported() {
    let home = open_home(System::Linux);
    let folder = fill(&home, "Videos/mine");
    fs::create_dir(home.path(".cache")).unwrap();
    link_to_folder(&folder, &home.path(".cache/link"));
    fs::write(home.path(".cache/file"), vec![1; LARGE]).unwrap();
    check_that_nothing_is_reported(&home);
}

#[test]
fn a_cancelled_scan_reports_nothing() {
    let mut home = open_home(System::Linux);
    fill(&home, ".cache/unheard-of");
    home.scan();
    let looked_at = home.disk.looked_at.lock().unwrap().len();
    let cancel = CancelToken::new();
    home.disk.looked_at.lock().unwrap().clear();
    home.disk.cancels_after = Some((looked_at, cancel.clone()));
    let (result, plan) = home.try_to_scan(&cancel);
    assert_eq!(result, Err(ProviderError::Cancelled));
    assert!(plan.items.is_empty());
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_whole_says_at_least() {
    use std::os::unix::fs::PermissionsExt;

    use crate::model::Size;

    let home = open_home(System::Linux);
    let folder = fill(&home, ".cache/unheard-of");
    home.write(".cache/unheard-of/closed/one");
    let close = |mode| {
        let closed = folder.join("closed");
        fs::set_permissions(closed, fs::Permissions::from_mode(mode)).unwrap();
    };
    close(0o000);
    let item = home.find_only();
    close(0o700);
    assert!(is_unknown_folder(&item));
    if !crate::platform::is_root_user() {
        assert!(matches!(item.size, Size::AtLeast(_)), "{item:?}");
    }
}

#[test]
fn the_model_of_chrome_says_which_setting_removes_it() {
    for (system, folder) in MODELS {
        let home = open_home(system);
        home.write(&format!("{folder}/2025.8.8.1141/weights.bin"));
        let plan = home.scan();
        let item = home.find(&plan, folder);
        assert!(explain_skip(&item).contains("On-device AI"));
        assert!(
            find_detail(&item, "Source")
                .unwrap()
                .starts_with("https://")
        );
        assert!(!is_unknown_folder(&item));
        assert_eq!(plan.items.len(), 1);
    }
}

#[test]
fn folders_of_the_system_say_which_way_removes_them() {
    for (system, folder, way) in [
        (System::Linux, "var/lib/systemd/coredump", "coredumpctl"),
        (System::Windows, "Windows.old", "Storage"),
    ] {
        let home = open_home(system);
        let root = home.owner_tools.find_root_of_the_disk().unwrap();
        fs::create_dir_all(&root).unwrap();
        let names = folder.split('/');
        let folder = names.fold(resolve_path(&root).unwrap(), |path, name| path.join(name));
        fs::create_dir_all(&folder).unwrap();
        assert!(home.scan().items.is_empty(), "{folder:?}");
        fs::write(folder.join("one"), "content").unwrap();
        let plan = home.scan();
        assert_eq!(plan.items.len(), 1, "{folder:?}");
        assert!(explain_skip(&plan.items[0]).contains(way));
        assert_eq!(plan.items[0].find_path().unwrap(), folder);
    }
}
