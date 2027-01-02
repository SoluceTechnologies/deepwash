use super::{Folder, check_each};
use crate::safety::System;

const ON_LINUX: [Folder; 4] = [
    Folder {
        caches: &[
            ".cache/JetBrains/IntelliJIdea2026.3/log",
            ".cache/JetBrains/PyCharm2026.3/log",
        ],
        stays: &[
            ".cache/JetBrains/IntelliJIdea2026.3/LocalHistory/changes.storageData",
            ".cache/JetBrains/IntelliJIdea2026.3/caches/content.dat",
            ".cache/JetBrains/IntelliJIdea2026.3/index/one",
            ".config/JetBrains/IntelliJIdea2026.3/options/editor.xml",
            ".config/JetBrains/IntelliJIdea2026.3/scratches/letter.txt",
            ".local/share/JetBrains/IntelliJIdea2026.3/plugin/lib/one.jar",
            ".local/share/JetBrains/Toolbox/apps/intellij/bin/idea",
        ],
    },
    Folder {
        caches: &[
            ".config/Code/Cache",
            ".config/Code/CachedData",
            ".config/Code/CachedExtensionVSIXs",
            ".config/VSCodium/Cache",
        ],
        stays: &[
            ".config/Code/Backups/1a2b/untitled/letter",
            ".config/Code/Local Storage/leveldb/one",
            ".config/Code/User/History/1a2b/entry.ts",
            ".config/Code/User/globalStorage/state.vscdb",
            ".config/Code/User/settings.json",
            ".config/Code/User/workspaceStorage/1a2b/state.vscdb",
            ".config/Code/Workspaces/1a2b/workspace.json",
            ".config/VSCodium/Backups/1a2b/untitled/letter",
            ".config/VSCodium/CachedExtensionVSIXs/one.tool-1.0.0",
            ".config/VSCodium/User/History/1a2b/entry.ts",
            ".vscode-oss/extensions/one.tool-1.0.0/package.json",
            ".vscode/extensions/one.tool-1.0.0/package.json",
            ".vscode/extensions/one.tool-1.1.0/package.json",
        ],
    },
    Folder {
        caches: &[".cache/zed", ".local/share/zed/logs/Zed.log.old"],
        stays: &[
            ".config/zed/settings.json",
            ".local/share/zed/db/0-stable/db.sqlite",
            ".local/share/zed/extensions/installed/one/extension.toml",
            ".local/share/zed/prompts/prompts-library-db.0.mdb/data.mdb",
            ".local/zed.app/libexec/zed-editor",
        ],
    },
    Folder {
        caches: &[".cache/sublime-text"],
        stays: &[
            ".cache/sublime-merge/entry",
            ".config/sublime-text/Installed Packages/mine.sublime-package",
            ".config/sublime-text/Local/Session.sublime_session",
            ".config/sublime-text/Packages/User/mine.sublime-snippet",
        ],
    },
];
const ON_MACOS: [Folder; 4] = [
    Folder {
        caches: &["Library/Logs/JetBrains/IntelliJIdea2026.3"],
        stays: &[
            "Library/Application Support/JetBrains/IntelliJIdea2026.3/scratches/letter.txt",
            "Library/Caches/JetBrains/IntelliJIdea2026.3/LocalHistory/changes.storageData",
            "Library/Caches/JetBrains/IntelliJIdea2026.3/caches/content.dat",
        ],
    },
    Folder {
        caches: &[
            "Library/Application Support/Code/CachedData",
            "Library/Application Support/Code/CachedExtensionVSIXs",
            "Library/Application Support/VSCodium/GPUCache",
        ],
        stays: &[
            "Library/Application Support/Code/Backups/1a2b/untitled/letter",
            "Library/Application Support/Code/User/History/1a2b/entry.ts",
            "Library/Application Support/VSCodium/Backups/1a2b/untitled/letter",
            "Library/Application Support/VSCodium/User/History/1a2b/entry.ts",
        ],
    },
    Folder {
        caches: &[
            "Library/Caches/Zed",
            "Library/Caches/dev.zed.Zed",
            "Library/Logs/Zed/Zed.log.old",
        ],
        stays: &[
            ".config/zed/prompts/mine.md",
            "Library/Application Support/Zed/db/0-stable/db.sqlite",
            "Library/Caches/dev.zed.Zed-Preview/entry",
        ],
    },
    Folder {
        caches: &["Library/Caches/Sublime Text"],
        stays: &[
            "Library/Application Support/Sublime Text/Local/Session.sublime_session",
            "Library/Caches/Sublime Merge/entry",
        ],
    },
];
const ON_WINDOWS: [Folder; 5] = [
    Folder {
        caches: &["AppData/Local/JetBrains/IntelliJIdea2026.3/log"],
        stays: &[
            "AppData/Local/JetBrains/IntelliJIdea2026.3/LocalHistory/changes.storageData",
            "AppData/Local/JetBrains/IntelliJIdea2026.3/caches/content.dat",
            "AppData/Local/JetBrains/Toolbox/bin/jetbrains-toolbox.exe",
            "AppData/Roaming/JetBrains/IntelliJIdea2026.3/scratches/letter.txt",
        ],
    },
    Folder {
        caches: &["AppData/Local/Microsoft/VisualStudio/18.0_b653d53f/ComponentModelCache"],
        stays: &[
            "AppData/Local/Microsoft/VisualStudio/18.0_b653d53f/Extensions/one/extension.vsixmanifest",
            "AppData/Local/Microsoft/VisualStudio/18.0_b653d53f/privateregistry.bin",
            "AppData/Local/Microsoft/VisualStudio/BackupFiles/letter.cs",
            "AppData/Roaming/Microsoft/VisualStudio/18.0_b653d53f/ApplicationPrivateSettings.xml",
        ],
    },
    Folder {
        caches: &[
            "AppData/Roaming/Code/CachedData",
            "AppData/Roaming/Code/CachedExtensionVSIXs",
            "AppData/Roaming/VSCodium/Code Cache",
        ],
        stays: &[
            "AppData/Roaming/Code/Backups/1a2b/untitled/letter",
            "AppData/Roaming/Code/User/History/1a2b/entry.ts",
            "AppData/Roaming/VSCodium/Backups/1a2b/untitled/letter",
            "AppData/Roaming/VSCodium/User/History/1a2b/entry.ts",
        ],
    },
    Folder {
        caches: &["AppData/Local/Zed/logs/Zed.log.old"],
        stays: &[
            "AppData/Local/Zed/db/0-stable/db.sqlite",
            "AppData/Local/Zed/prompts/prompts-library-db.0.mdb/data.mdb",
            "AppData/Roaming/Zed/settings.json",
        ],
    },
    Folder {
        caches: &["AppData/Local/Sublime Text"],
        stays: &[
            "AppData/Local/Sublime Merge/entry",
            "AppData/Roaming/Sublime Text/Local/Session.sublime_session",
        ],
    },
];

#[test]
fn the_local_history_and_the_unsaved_files_of_editors_stay() {
    check_each(&[System::Linux], &ON_LINUX);
    check_each(&[System::MacOs], &ON_MACOS);
    check_each(&[System::Windows], &ON_WINDOWS);
}
