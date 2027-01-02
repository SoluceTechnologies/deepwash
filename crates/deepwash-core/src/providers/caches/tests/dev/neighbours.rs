use super::{Folder, check_that_only_the_caches_go};
use crate::safety::System;

const ON_LINUX: [Folder; 9] = [
    Folder {
        caches: &[".cache/coursier/v1"],
        stays: &[
            ".cache/coursier/arc/https/tool/bin/tool",
            ".cache/coursier/jvm/temurin@21/bin/java",
            ".local/share/coursier/bin/scala",
        ],
    },
    Folder {
        caches: &[".cache/ms-playwright"],
        stays: &[
            ".cache/ms-playwright-mcp/mcp-chrome-1a2b/Default/Cookies",
            "Projects/app/playwright/.auth/user.json",
        ],
    },
    Folder {
        caches: &[".cache/pre-commit"],
        stays: &[
            ".cache/pre-commit-ci/entry",
            "Projects/app/.pre-commit-config.yaml",
        ],
    },
    Folder {
        caches: &[".cache/Cypress"],
        stays: &[
            ".config/Cypress/cy/production/browsers/chrome/Default/Cookies",
            ".config/Cypress/cy/production/cache",
        ],
    },
    Folder {
        caches: &[".cache/puppeteer"],
        stays: &[
            ".cache/chrome-devtools-mcp/chrome-profile/Default/Cookies",
            ".puppeteerrc.cjs",
        ],
    },
    Folder {
        caches: &[".cache/electron"],
        stays: &[
            ".cache/electron-builder/entry",
            ".config/Electron/Local Storage/entry",
        ],
    },
    Folder {
        caches: &[".cache/node-gyp"],
        stays: &[".cache/node/entry", ".node_repl_history"],
    },
    Folder {
        caches: &[".cache/prisma"],
        stays: &[".cache/prisma-python/entry", "Projects/app/prisma/dev.db"],
    },
    Folder {
        caches: &[".yarn/berry/cache", ".yarn/berry/metadata/npm"],
        stays: &[
            ".yarn/berry/index/1a/2b",
            ".yarn/berry/metadata/other",
            ".yarn/berry/telemetry.json",
            ".yarnrc.yml",
        ],
    },
];
const ON_MACOS: Folder = Folder {
    caches: &["Library/Caches/Coursier/v1"],
    stays: &[
        "Library/Caches/Coursier/arc/https/tool/bin/tool",
        "Library/Caches/Coursier/jvm/temurin@21/Contents/Home/bin/java",
    ],
};
const ON_WINDOWS: [Folder; 2] = [
    Folder {
        caches: &["AppData/Local/Coursier/Cache/v1"],
        stays: &[
            "AppData/Local/Coursier/Cache/arc/https/tool/tool",
            "AppData/Local/Coursier/Cache/jvm/temurin@21/bin/java",
            "AppData/Local/Coursier/data/bin/scala",
        ],
    },
    Folder {
        caches: &["AppData/Local/Mozilla/sccache/cache"],
        stays: &[
            "AppData/Local/Mozilla/sccache/config/config",
            "AppData/Roaming/Mozilla/sccache/config/config",
        ],
    },
];

#[test]
fn what_stands_beside_a_cache_stays() {
    for folder in &ON_LINUX {
        check_that_only_the_caches_go(System::Linux, folder);
    }
    check_that_only_the_caches_go(System::MacOs, &ON_MACOS);
    for folder in &ON_WINDOWS {
        check_that_only_the_caches_go(System::Windows, folder);
    }
}
