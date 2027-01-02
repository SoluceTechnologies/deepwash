use super::{Folder, SYSTEMS, check_each, open_home};
use crate::model::Risk;
use crate::safety::System;

const OFFLINE_MEDIA: [&str; 2] = [
    "AppData/Local/Spotify/Data",
    "AppData/Local/Spotify/Storage",
];
const ON_LINUX: [Folder; 4] = [
    Folder {
        caches: &[
            ".config/obsidian/Cache",
            ".config/obsidian/GPUCache",
            ".var/app/md.obsidian.Obsidian/config/obsidian/Code Cache",
        ],
        stays: &[
            ".config/obsidian/IndexedDB/site/000003.log",
            ".config/obsidian/Local Storage/leveldb/000003.log",
            ".config/obsidian/My notes/letter.md",
            ".config/obsidian/id",
            ".config/obsidian/obsidian.json",
            "Documents/Notes/.obsidian/workspace.json",
            "Documents/Notes/letter.md",
        ],
    },
    Folder {
        caches: &[
            ".config/obs-studio/crashes/Crash 2027-01-01.txt",
            ".config/obs-studio/logs/2027-01-01.txt",
            ".config/obs-studio/profiler_data/2027-01-01.csv.gz",
            ".var/app/com.obsproject.Studio/config/obs-studio/logs/2027-01-01.txt",
        ],
        stays: &[
            ".config/obs-studio/basic/profiles/Mine/service.json",
            ".config/obs-studio/basic/scenes/Mine.json",
            ".config/obs-studio/global.ini",
            ".config/obs-studio/plugin_config/obs-browser/Cookies",
            ".config/obs-studio/plugins/mine/bin/mine.so",
        ],
    },
    Folder {
        caches: &[".cache/blender"],
        stays: &[
            ".config/blender/5.1/config/userpref.blend",
            ".config/blender/5.1/scripts/addons/mine.py",
        ],
    },
    Folder {
        caches: &[
            ".cache/darktable",
            ".var/app/org.darktable.Darktable/cache/darktable",
        ],
        stays: &[
            ".config/darktable/data.db",
            ".config/darktable/library.db",
            ".config/darktable/styles/mine.dtstyle",
            ".local/share/darktable/models/mine/model.onnx",
            ".var/app/org.darktable.Darktable/config/darktable/library.db",
        ],
    },
];
const ON_MACOS: [Folder; 4] = [
    Folder {
        caches: &["Library/Application Support/obsidian/Cache"],
        stays: &[
            "Library/Application Support/obsidian/IndexedDB/site/000003.log",
            "Library/Application Support/obsidian/obsidian.json",
        ],
    },
    Folder {
        caches: &[
            "Library/Application Support/obs-studio/logs/2027-01-01.txt",
            "Library/Application Support/obs-studio/profiler_data/2027-01-01.csv.gz",
        ],
        stays: &["Library/Application Support/obs-studio/basic/scenes/Mine.json"],
    },
    Folder {
        caches: &[".cache/darktable", "Library/Caches/Blender"],
        stays: &[
            ".config/darktable/library.db",
            "Library/Application Support/Blender/5.1/config/userpref.blend",
        ],
    },
    Folder {
        caches: &[],
        stays: &[
            "Library/Application Support/Adobe/Common/Media Cache Files/one.cfa",
            "Library/Application Support/Spotify/PersistentCache/Storage/0a/one.file",
            "Library/Caches/com.spotify.client/Data/0a/one.file",
        ],
    },
];
const ON_WINDOWS: [Folder; 5] = [
    Folder {
        caches: &["AppData/Roaming/Obsidian/Cache"],
        stays: &[
            "AppData/Roaming/Obsidian/IndexedDB/site/000003.log",
            "AppData/Roaming/Obsidian/obsidian.json",
        ],
    },
    Folder {
        caches: &["AppData/Roaming/obs-studio/crashes/Crash 2027-01-01.txt"],
        stays: &["AppData/Roaming/obs-studio/basic/scenes/Mine.json"],
    },
    Folder {
        caches: &[
            "AppData/Local/Blender Foundation/Blender/Cache",
            "AppData/Local/Microsoft/Windows/INetCache/darktable",
        ],
        stays: &[
            "AppData/Local/Microsoft/Windows/INetCache/IE/one",
            "AppData/Local/darktable/library.db",
            "AppData/Roaming/Blender Foundation/Blender/5.1/autosave/mine.blend",
            "AppData/Roaming/Blender Foundation/Blender/5.1/config/userpref.blend",
        ],
    },
    Folder {
        caches: &[],
        stays: &[
            "AppData/Roaming/Adobe/Common/Essential Graphics/mine.mogrt",
            "AppData/Roaming/Adobe/Common/Media Cache Files/one.cfa",
            "AppData/Roaming/Adobe/Common/Media Cache/one.mcdb",
            "AppData/Roaming/Adobe/Common/Motion Graphics Templates/mine.mogrt",
            "AppData/Roaming/Adobe/Premiere Pro/26.0/Profile-me/Settings/mine.prfpset",
            "Documents/Adobe/Premiere Pro/26.0/Adobe Premiere Pro Auto-Save/mine.prproj",
        ],
    },
    Folder {
        caches: &OFFLINE_MEDIA,
        stays: &[
            "AppData/Local/Spotify/Browser/Cookies",
            "AppData/Local/Spotify/Users/me-user/local-files.bnk",
            "AppData/Roaming/Spotify/Spotify.exe",
            "AppData/Roaming/Spotify/prefs",
        ],
    },
];

#[test]
fn notes_scenes_settings_and_libraries_of_applications_stay() {
    check_each(&[System::Linux], &ON_LINUX);
    check_each(&[System::MacOs], &ON_MACOS);
    check_each(&[System::Windows], &ON_WINDOWS);
}

#[test]
fn offline_media_is_data() {
    for place in OFFLINE_MEDIA {
        let home = open_home(System::Windows);
        home.write(&format!("{place}/0a/one.file"));
        let item = home.find_only();
        assert_eq!(item.risk, Risk::Data, "{place}");
        assert!(!item.preselected, "{place}");
    }
}

#[test]
fn the_thumbnails_of_a_large_collection_are_not_ticked() {
    for system in SYSTEMS {
        let home = open_home(system);
        home.write(match system {
            System::Windows => "AppData/Local/Microsoft/Windows/INetCache/darktable/one.jpg",
            System::Linux | System::MacOs => ".cache/darktable/mipmaps-1a2b.d/0/one.jpg",
        });
        assert!(!home.find_only().preselected, "{system:?}");
    }
}
