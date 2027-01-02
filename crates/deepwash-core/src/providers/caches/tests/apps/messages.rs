use super::{Folder, check_each, open_home};
use crate::model::Risk;
use crate::safety::System;

const ON_LINUX: [Folder; 3] = [
    Folder {
        caches: &[
            ".config/discord/Cache",
            ".config/discord/Code Cache",
            ".var/app/com.discordapp.Discord/config/discord/GPUCache",
        ],
        stays: &[
            ".config/discord/0.0.999/modules/discord_voice/index.js",
            ".config/discord/Cookies",
            ".config/discord/IndexedDB/site/000003.log",
            ".config/discord/Local Storage/leveldb/000003.log",
            ".config/discord/settings.json",
            ".var/app/com.discordapp.Discord/config/discord/Local Storage/leveldb/000003.log",
            ".var/app/com.discordapp.Discord/data/mediapipe_models/one.tflite",
        ],
    },
    Folder {
        caches: &[
            ".cache/thunderbird/a1b2c3d4.default/cache2",
            ".cache/thunderbird/a1b2c3d4.default/startupCache",
        ],
        stays: &[
            ".cache/thunderbird/a1b2c3d4.default/safebrowsing/one",
            ".thunderbird/a1b2c3d4.default/ImapMail/mail.example.org/INBOX",
            ".thunderbird/a1b2c3d4.default/Mail/Local Folders/Drafts",
            ".thunderbird/a1b2c3d4.default/cache2/entry",
            ".thunderbird/a1b2c3d4.default/logins.json",
            ".var/app/org.mozilla.Thunderbird/cache/thunderbird/a1b2c3d4.default/cache2/entry",
        ],
    },
    Folder {
        caches: &[
            ".TelegramDesktop/tdata/user_data/cache",
            ".local/share/TelegramDesktop/tdata/user_data#2/media_cache",
            ".local/share/TelegramDesktop/tdata/user_data/cache",
            ".local/share/TelegramDesktop/tdata/user_data/media_cache",
        ],
        stays: &[
            ".local/share/TelegramDesktop/tdata/D877F783D5D3EF8C/configs",
            ".local/share/TelegramDesktop/tdata/D877F783D5D3EF8C/maps",
            ".local/share/TelegramDesktop/tdata/D877F783D5D3EF8C/voice_drafts/one",
            ".local/share/TelegramDesktop/tdata/D877F783D5D3EF8Cs",
            ".local/share/TelegramDesktop/tdata/key_datas",
            ".local/share/TelegramDesktop/tdata/settingss",
            ".local/share/TelegramDesktop/tdata/user_data/support/one",
            ".local/share/TelegramDesktop/tdata/user_data/wvbots/Cookies",
            "Downloads/Telegram Desktop/letter.pdf",
        ],
    },
];
const ON_MACOS: [Folder; 3] = [
    Folder {
        caches: &["Library/Application Support/discord/Cache"],
        stays: &[
            "Library/Application Support/discord/Cookies",
            "Library/Application Support/discord/Local Storage/leveldb/000003.log",
        ],
    },
    Folder {
        caches: &[
            "Library/Caches/Thunderbird/Profiles/a1b2c3d4.default/cache2",
            "Library/Caches/Thunderbird/Profiles/a1b2c3d4.default/startupCache",
        ],
        stays: &[
            "Library/Thunderbird/Profiles/a1b2c3d4.default/ImapMail/mail.example.org/INBOX",
            "Library/Thunderbird/Profiles/a1b2c3d4.default/cache2/entry",
        ],
    },
    Folder {
        caches: &["Library/Application Support/Telegram Desktop/tdata/user_data/media_cache"],
        stays: &[
            "Library/Application Support/Telegram Desktop/tdata/key_datas",
            "Library/Group Containers/6N38VWS5BX.ru.keepcoder.Telegram/stable/account-1/postbox/db/db_sqlite",
        ],
    },
];
const ON_WINDOWS: [Folder; 4] = [
    Folder {
        caches: &["AppData/Roaming/discord/Cache"],
        stays: &[
            "AppData/Local/Discord/app-1.0.0/Discord.exe",
            "AppData/Roaming/discord/Local Storage/leveldb/000003.log",
            "AppData/Roaming/discord/settings.json",
        ],
    },
    Folder {
        caches: &["AppData/Local/Thunderbird/Profiles/a1b2c3d4.default/cache2"],
        stays: &[
            "AppData/Roaming/Thunderbird/Profiles/a1b2c3d4.default/Mail/Local Folders/Sent",
            "AppData/Roaming/Thunderbird/Profiles/a1b2c3d4.default/cache2/entry",
        ],
    },
    Folder {
        caches: &["AppData/Roaming/Telegram Desktop/tdata/user_data/cache"],
        stays: &[
            "AppData/Roaming/Telegram Desktop/Telegram.exe",
            "AppData/Roaming/Telegram Desktop/tdata/key_datas",
        ],
    },
    Folder {
        caches: &[
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/Cache",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/Code Cache",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/GPUCache",
        ],
        stays: &[
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/Backgrounds/Uploads/picture.png",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/Cookies",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/IndexedDB/site/000003.log",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/Service Worker/CacheStorage/site/entry",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/WV2Profile_tfw/WebStorage/1/CacheStorage/entry",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/Logs/one.log",
            "AppData/Local/Packages/MSTeams_8wekyb3d8bbwe/Settings/settings.dat",
        ],
    },
];

#[test]
fn messages_drafts_and_logins_stay() {
    check_each(&[System::Linux], &ON_LINUX);
    check_each(&[System::MacOs], &ON_MACOS);
    check_each(&[System::Windows], &ON_WINDOWS);
}

#[test]
fn a_cache_that_holds_messages_or_their_files_may_be_unique() {
    for cache in [
        ".cache/thunderbird/a1b2c3d4.default/cache2",
        ".local/share/TelegramDesktop/tdata/user_data/cache",
        ".local/share/TelegramDesktop/tdata/user_data/media_cache",
    ] {
        let home = open_home(System::Linux);
        home.write(&format!("{cache}/entry"));
        let item = home.find_only();
        assert_eq!(item.risk, Risk::Data, "{cache}");
        assert!(!item.preselected, "{cache}");
    }
}
