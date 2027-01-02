use super::{Folder, SYSTEMS, check_that_only_the_caches_go};
use crate::safety::System;

const ON_EVERY_SYSTEM: [Folder; 6] = [
    Folder {
        caches: &[".bun/install/cache"],
        stays: &[".bunfig.toml", ".npmrc", ".yarnrc", ".yarnrc.yml"],
    },
    Folder {
        caches: &[
            ".cargo/git/checkouts",
            ".cargo/git/db",
            ".cargo/registry/cache",
            ".cargo/registry/src",
        ],
        stays: &[
            ".cargo/config.toml",
            ".cargo/credentials",
            ".cargo/credentials.toml",
            ".cargo/registry/index/entry",
        ],
    },
    Folder {
        caches: &[".m2/repository"],
        stays: &[
            ".m2/settings-security.xml",
            ".m2/settings.xml",
            ".m2/toolchains.xml",
        ],
    },
    Folder {
        caches: &[".gradle/caches", ".gradle/wrapper/dists"],
        stays: &[
            ".gradle/daemon/9.0/registry.bin",
            ".gradle/gradle.properties",
            ".gradle/init.d/company.gradle",
        ],
    },
    Folder {
        caches: &[
            ".expo/android-apk-cache",
            ".expo/expo-go",
            ".expo/ios-simulator-app-cache",
            ".expo/native-modules-cache",
            ".expo/versions-cache",
        ],
        stays: &[".expo/state.json"],
    },
    Folder {
        caches: &[".android/build-cache"],
        stays: &[
            ".android/adbkey",
            ".android/avd/phone.avd/userdata-qemu.img",
            ".android/debug.keystore",
        ],
    },
];
const ON_LINUX: [Folder; 2] = [
    Folder {
        caches: &[".npm/_cacache"],
        stays: &[".npm/_logs/log", ".npmrc"],
    },
    Folder {
        caches: &[".cache/pip", ".cache/pypoetry/artifacts"],
        stays: &[
            ".config/pip/pip.conf",
            ".config/pypoetry/auth.toml",
            ".netrc",
            ".pypirc",
        ],
    },
];

#[test]
fn credentials_beside_a_cache_stay() {
    for system in SYSTEMS {
        for folder in &ON_EVERY_SYSTEM {
            check_that_only_the_caches_go(system, folder);
        }
    }
    for folder in &ON_LINUX {
        check_that_only_the_caches_go(System::Linux, folder);
    }
}
