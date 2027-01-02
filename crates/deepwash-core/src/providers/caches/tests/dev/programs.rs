use super::{Folder, SYSTEMS, check_that_only_the_caches_go};
use crate::safety::System;

const ON_EVERY_SYSTEM: [Folder; 1] = [Folder {
    caches: &[".bun/install/cache"],
    stays: &[
        ".bun/bin/bun",
        ".bun/install/global/node_modules/tool/index.js",
        ".deno/bin/deno",
    ],
}];
const ON_LINUX_AND_MACOS: [Folder; 1] = [Folder {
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
}];
const ON_LINUX: [Folder; 2] = [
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
