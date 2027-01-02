use super::{Folder, SYSTEMS, check_each, open_home};
use crate::model::Risk;
use crate::safety::System;

const KDENLIVE: [Folder; 2] = [
    Folder {
        caches: &[
            ".cache/kdenlive/1700000000000/audiothumbs",
            ".cache/kdenlive/1700000000000/preview",
            ".cache/kdenlive/1700000000000/videothumbs",
        ],
        stays: &[
            ".cache/kdenlive/1700000000000/masks/mine.mkv",
            ".cache/kdenlive/1700000000000/sequences/one.mlt",
            ".cache/kdenlive/1700000000000/workfiles/one.mlt",
            ".cache/kdenlive/proxy/one.mkv",
            ".local/share/kdenlive/.backup/mine-1700000000000.kdenlive",
            ".local/share/stalefiles/kdenlive/mine.kdenlive",
            "Videos/Mine/.backup/mine-1700000000000.kdenlive",
            "Videos/Mine/cachefiles/1700000000000/preview/one.mp4",
            "Videos/Mine/mine.kdenlive",
        ],
    },
    Folder {
        caches: &[".var/app/org.kde.kdenlive/cache/kdenlive/1700000000000/preview"],
        stays: &[
            ".var/app/org.kde.kdenlive/cache/kdenlive/1700000000000/masks/mine.mkv",
            ".var/app/org.kde.kdenlive/data/stalefiles/kdenlive/mine.kdenlive",
        ],
    },
];
const ENGINES_ON_LINUX: [Folder; 2] = [
    Folder {
        caches: &[".cache/Unity/upm/db", ".cache/Unity/upm/packages"],
        stays: &[
            ".cache/Unity/upm/mine/letter",
            ".config/unity3d/Unity/licenses/UnityEntitlementLicense.xml",
            ".local/share/unity3d/Asset Store-5.x/Mine/one.unitypackage",
            ".upmconfig.toml",
            "Projects/Game/Assets/mine.unity",
        ],
    },
    Folder {
        caches: &[],
        stays: &[
            ".cache/godot/one",
            ".local/share/godot/app_userdata/Game/save.dat",
            ".local/share/godot/export_templates/4.5.stable/linux_release.x86_64",
        ],
    },
];
const ENGINES_ON_MACOS: [Folder; 2] = [
    Folder {
        caches: &[
            "Library/Caches/Unity/upm/db",
            "Library/Caches/Unity/upm/git-lfs",
        ],
        stays: &[
            "Library/Application Support/Unity/Unity_lic.ulf",
            "Library/Unity/Asset Store-5.x/Mine/one.unitypackage",
        ],
    },
    Folder {
        caches: &["Library/Caches/Godot"],
        stays: &[
            "Library/Application Support/Godot/app_userdata/Game/save.dat",
            "Library/Application Support/Godot/export_templates/4.5.stable/macos.zip",
        ],
    },
];
const ENGINES_ON_WINDOWS: [Folder; 1] = [Folder {
    caches: &["AppData/Local/Unity/cache/upm/db"],
    stays: &[
        "AppData/Local/Temp/Godot/one",
        "AppData/Local/Unity/cache/npm/one",
        "AppData/Local/Unity/licenses/UnityEntitlementLicense.xml",
        "AppData/Roaming/Godot/app_userdata/Game/save.dat",
        "AppData/Roaming/Unity/Asset Store-5.x/Mine/one.unitypackage",
    ],
}];

#[test]
fn autosaves_and_previews_of_editors_are_not_mixed() {
    check_each(&[System::Linux], &KDENLIVE);
    let home = open_home(System::Linux);
    home.write(".cache/kdenlive/1700000000000/preview/one.mp4");
    let preview = home.find_only();
    assert_eq!(preview.risk, Risk::Costly);
    assert!(!preview.preselected);
}

#[test]
fn licences_bought_assets_and_saved_data_of_game_engines_stay() {
    check_each(&[System::Linux], &ENGINES_ON_LINUX);
    check_each(&[System::MacOs], &ENGINES_ON_MACOS);
    check_each(&[System::Windows], &ENGINES_ON_WINDOWS);
}

#[test]
fn the_packages_of_unity_are_not_ticked() {
    for system in SYSTEMS {
        let home = open_home(system);
        home.write(match system {
            System::Linux => ".cache/Unity/upm/db/one",
            System::MacOs => "Library/Caches/Unity/upm/db/one",
            System::Windows => "AppData/Local/Unity/cache/upm/db/one",
        });
        assert_eq!(home.find_only().risk, Risk::Costly, "{system:?}");
    }
}
