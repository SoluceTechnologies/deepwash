use super::{Folder, SYSTEMS, check_each, open_home};
use crate::model::Risk;
use crate::safety::System;

const ON_LINUX: [Folder; 2] = [
    Folder {
        caches: &[
            ".local/share/Steam/steamapps/shadercache/230410",
            ".local/share/Steam/steamapps/shadercache/253230",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/shadercache/230410",
        ],
        stays: &[
            ".local/share/Steam/config/loginusers.vdf",
            ".local/share/Steam/steamapps/appmanifest_230410.acf",
            ".local/share/Steam/steamapps/common/Game/game.x86_64",
            ".local/share/Steam/steamapps/compatdata/230410/pfx/drive_c/users/steamuser/Saved Games/one.sav",
            ".local/share/Steam/steamapps/workshop/content/230410/one",
            ".local/share/Steam/userdata/1234/230410/remote/one.sav",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam/userdata/1234/230410/remote/one.sav",
        ],
    },
    Folder {
        caches: &[".minecraft/logs/2027-01-01-1.log.gz"],
        stays: &[
            ".minecraft/launcher_accounts.json",
            ".minecraft/options.txt",
            ".minecraft/resourcepacks/mine.zip",
            ".minecraft/saves/Mine/level.dat",
            ".minecraft/screenshots/one.png",
            ".minecraft/webcache2/Cookies",
        ],
    },
];
const ON_MACOS: [Folder; 1] = [Folder {
    caches: &["Library/Application Support/minecraft/logs/2027-01-01-1.log.gz"],
    stays: &[
        "Library/Application Support/Steam/steamapps/shadercache/230410/one",
        "Library/Application Support/Steam/userdata/1234/230410/remote/one.sav",
        "Library/Application Support/minecraft/saves/Mine/level.dat",
    ],
}];
const ON_WINDOWS: [Folder; 1] = [Folder {
    caches: &["AppData/Roaming/.minecraft/logs/2027-01-01-1.log.gz"],
    stays: &[
        "AppData/Local/EpicGamesLauncher/Saved/Config/Windows/GameUserSettings.ini",
        "AppData/Local/EpicGamesLauncher/Saved/webcache/Cookies",
        "AppData/Roaming/.minecraft/saves/Mine/level.dat",
        "AppData/Roaming/.minecraft/screenshots/one.png",
        "Saved Games/Mine/one.sav",
    ],
}];

#[test]
fn saved_games_stay() {
    check_each(&[System::Linux], &ON_LINUX);
    check_each(&[System::MacOs], &ON_MACOS);
    check_each(&[System::Windows], &ON_WINDOWS);
}

#[test]
fn the_shaders_of_a_game_are_not_ticked() {
    let home = open_home(System::Linux);
    home.write(".local/share/Steam/steamapps/shadercache/230410/fozpipelinesv6/one.foz");
    let shaders = home.find_only();
    assert_eq!(shaders.risk, Risk::Costly);
    assert!(!shaders.preselected);
}

#[test]
fn the_chat_in_the_logs_of_a_game_may_be_unique() {
    for system in SYSTEMS {
        let home = open_home(system);
        home.write(match system {
            System::Linux => ".minecraft/logs/one.log.gz",
            System::MacOs => "Library/Application Support/minecraft/logs/one.log.gz",
            System::Windows => "AppData/Roaming/.minecraft/logs/one.log.gz",
        });
        let log = home.find_only();
        assert_eq!(log.risk, Risk::Data, "{system:?}");
        assert!(!log.preselected, "{system:?}");
    }
}
