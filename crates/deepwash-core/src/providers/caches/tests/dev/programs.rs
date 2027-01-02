use super::{Folder, SYSTEMS, check_that_only_the_caches_go};
use crate::safety::System;

const ON_EVERY_SYSTEM: [Folder; 6] = [
    Folder {
        caches: &[".gradle/caches"],
        stays: &[".gradle/jdks/21/bin/java"],
    },
    Folder {
        caches: &[".bun/install/cache"],
        stays: &[
            ".bun/bin/bun",
            ".bun/install/global/node_modules/tool/index.js",
            ".deno/bin/deno",
        ],
    },
    Folder {
        caches: &[".cargo/registry/cache"],
        stays: &[
            ".cargo/.crates.toml",
            ".cargo/.crates2.json",
            ".cargo/bin/tool",
        ],
    },
    Folder {
        caches: &[".rustup/downloads"],
        stays: &[
            ".rustup/settings.toml",
            ".rustup/toolchains/stable/bin/rustc",
        ],
    },
    Folder {
        caches: &["go/pkg/mod"],
        stays: &[
            "go/bin/tool",
            "go/pkg/sumdb/sum.golang.org/latest",
            "go/src/work/main.go",
        ],
    },
    Folder {
        caches: &[".ccache/0", ".ccache/f"],
        stays: &[".ccache/ccache.conf"],
    },
];
const ON_LINUX_AND_MACOS: [Folder; 3] = [
    Folder {
        caches: &[".pub-cache/git", ".pub-cache/hosted"],
        stays: &[
            ".pub-cache/active_roots/one",
            ".pub-cache/bin/tool",
            ".pub-cache/credentials.json",
            ".pub-cache/global_packages/tool/pubspec.lock",
        ],
    },
    Folder {
        caches: &[
            ".nvm/.cache/bin/node-v22.0.0",
            ".nvm/.cache/src/node-v20.0.0",
        ],
        stays: &[
            ".nvm/.cache/locks/v22.0.0",
            ".nvm/alias/default",
            ".nvm/versions/node/v22.0.0/bin/node",
            ".nvm/versions/node/v22.0.0/lib/node_modules/tool/index.js",
        ],
    },
    Folder {
        caches: &[".pyenv/cache/Python-3.13.0.tar.xz"],
        stays: &[
            ".pyenv/plugins/mine/run",
            ".pyenv/shims/python",
            ".pyenv/versions/3.13.0/bin/python",
        ],
    },
];
const ON_LINUX: [Folder; 5] = [
    Folder {
        caches: &[".npm/_cacache"],
        stays: &[
            ".npm-global/lib/node_modules/tool/index.js",
            ".npm/_npx/1a2b/node_modules/server/index.js",
        ],
    },
    Folder {
        caches: &[".cache/yarn/v6", ".yarn/berry/cache"],
        stays: &[
            ".config/yarn/global/node_modules/tool/index.js",
            ".yarn/berry/index/1a/2b",
            ".yarn/bin/yarn",
        ],
    },
    Folder {
        caches: &[".cache/pip"],
        stays: &[
            ".cache/pipx/1a2b/bin/tool",
            ".local/pipx/venvs/tool/bin/tool",
            ".local/share/pipx/venvs/tool/bin/tool",
            ".local/share/virtualenvs/work/bin/python",
        ],
    },
    Folder {
        caches: &[
            ".cache/pypoetry/artifacts",
            ".cache/pypoetry/cache/repositories",
        ],
        stays: &[".cache/pypoetry/virtualenvs/work/bin/python"],
    },
    Folder {
        caches: &[".arduino15/staging", ".cache/arduino"],
        stays: &[
            ".arduino15/arduino-cli.yaml",
            ".arduino15/packages/arduino/hardware/core",
            "Arduino/Blink/Blink.ino",
        ],
    },
];
const ON_WINDOWS: Folder = Folder {
    caches: &[
        "AppData/Local/Yarn/Berry/cache",
        "AppData/Local/Yarn/Cache/v6",
        "AppData/Local/npm-cache/_cacache",
    ],
    stays: &[
        "AppData/Local/Yarn/Data/global/node_modules/tool/index.js",
        "AppData/Roaming/npm/node_modules/tool/index.js",
    ],
};

#[test]
fn installed_programs_stay() {
    for system in SYSTEMS {
        for folder in &ON_EVERY_SYSTEM {
            check_that_only_the_caches_go(system, folder);
        }
    }
    for system in [System::Linux, System::MacOs] {
        for folder in &ON_LINUX_AND_MACOS {
            check_that_only_the_caches_go(system, folder);
        }
    }
    for folder in &ON_LINUX {
        check_that_only_the_caches_go(System::Linux, folder);
    }
    check_that_only_the_caches_go(System::Windows, &ON_WINDOWS);
}

#[test]
fn what_programs_keep_with_their_caches_stays() {
    let of_deno = Folder {
        caches: &[
            ".cache/deno/dl",
            ".cache/deno/gen",
            ".cache/deno/npm",
            ".cache/deno/registries",
            ".cache/deno/remote",
        ],
        stays: &[
            ".cache/deno/deno_history.txt",
            ".cache/deno/location_data/1a2b/kv.sqlite3",
        ],
    };
    let of_corepack = Folder {
        caches: &[".cache/node/corepack/v1"],
        stays: &[".cache/node/corepack/lastKnownGood.json"],
    };
    for folder in [of_deno, of_corepack] {
        check_that_only_the_caches_go(System::Linux, &folder);
    }
}

#[test]
fn xcode_archives_are_not_offered() {
    let folder = Folder {
        caches: &["Library/Developer/Xcode/DerivedData/App-abc"],
        stays: &[
            "Library/Developer/CoreSimulator/Devices/1A2B/data/letter",
            "Library/Developer/Xcode/Archives/2027-01-01/App.xcarchive/Info.plist",
            "Library/Developer/Xcode/UserData/CodeSnippets/mine.codesnippet",
            "Library/MobileDevice/Provisioning Profiles/mine.mobileprovision",
        ],
    };
    check_that_only_the_caches_go(System::MacOs, &folder);
}

#[test]
fn the_local_history_of_android_studio_stays() {
    let folder = Folder {
        caches: &[".cache/Google/AndroidStudio2026.1/log"],
        stays: &[
            ".cache/Google/AndroidStudio2026.1/LocalHistory/changes.storageData",
            ".cache/Google/AndroidStudio2026.1/caches/content.dat",
        ],
    };
    check_that_only_the_caches_go(System::Linux, &folder);
}
