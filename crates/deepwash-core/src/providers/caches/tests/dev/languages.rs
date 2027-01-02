use super::{Folder, LINUX_AND_MACOS, SYSTEMS, check_each};
use crate::safety::System;

const CREDENTIALS_ON_EVERY_SYSTEM: [Folder; 5] = [
    Folder {
        caches: &[".bundle/cache"],
        stays: &[".bundle/config", ".bundle/plugin/index"],
    },
    Folder {
        caches: &[".cache/gem/specs", ".gem/specs"],
        stays: &[
            ".cache/gem/gems/mine-1.0.gem",
            ".gem/credentials",
            ".gemrc",
            ".local/share/gem/credentials",
        ],
    },
    Folder {
        caches: &[".nuget/packages"],
        stays: &[
            ".config/NuGet/NuGet.Config",
            ".nuget/NuGet/NuGet.Config",
            ".nuget/plugins/netcore/tool/tool.dll",
        ],
    },
    Folder {
        caches: &[".hex/packages"],
        stays: &[".hex/cache.ets", ".hex/hex.config"],
    },
    Folder {
        caches: &[".julia/compiled"],
        stays: &[
            ".julia/config/startup.jl",
            ".julia/dev/Mine/src/Mine.jl",
            ".julia/environments/v1.12/Project.toml",
            ".julia/packages/Plots/1a2b/src/Plots.jl",
            ".julia/scratchspaces/1a2b/letter",
        ],
    },
];
const CREDENTIALS_ON_LINUX_AND_MACOS: [Folder; 3] = [
    Folder {
        caches: &[".stack/pantry"],
        stays: &[
            ".stack/config.yaml",
            ".stack/global-project/stack.yaml",
            ".stack/stack.sqlite3",
            ".stack/upload/credentials.json",
        ],
    },
    Folder {
        caches: &[".cabal/packages"],
        stays: &[".cabal/config", ".cabal/logs/build.log"],
    },
    Folder {
        caches: &[".cpan/sources"],
        stays: &[
            ".cpan/Bundle/Snapshot_2027_01_01_00.pm",
            ".cpan/CPAN/MyConfig.pm",
            ".cpan/build/Module-1.0-0/lib/patched.pm",
            ".cpan/histfile",
            ".cpan/prefs/mine.yml",
        ],
    },
];
const CREDENTIALS_ON_LINUX: [Folder; 1] = [Folder {
    caches: &[".cache/composer", ".composer/cache"],
    stays: &[
        ".composer/auth.json",
        ".composer/composer.json",
        ".config/composer/auth.json",
        ".local/share/composer/2.9.0.phar",
    ],
}];
const CREDENTIALS_ON_MACOS: [Folder; 1] = [Folder {
    caches: &["Library/Caches/composer"],
    stays: &[".composer/auth.json", ".composer/composer.json"],
}];
const CREDENTIALS_ON_WINDOWS: [Folder; 3] = [
    Folder {
        caches: &[
            "AppData/Local/Composer/files",
            "AppData/Local/Composer/repo",
            "AppData/Local/Composer/vcs",
        ],
        stays: &[
            "AppData/Local/Composer/.htaccess",
            "AppData/Roaming/Composer/auth.json",
            "AppData/Roaming/Composer/vendor/bin/tool",
        ],
    },
    Folder {
        caches: &[
            "AppData/Local/NuGet/plugins-cache",
            "AppData/Local/NuGet/v3-cache",
        ],
        stays: &[
            "AppData/Local/MicrosoftCredentialProvider/SessionTokenCache.dat",
            "AppData/Local/NuGet/other/entry",
            "AppData/Roaming/NuGet/NuGet.Config",
        ],
    },
    Folder {
        caches: &["AppData/Roaming/stack/pantry"],
        stays: &[
            "AppData/Local/Programs/stack/x86_64-windows/ghc-9.12/bin/ghc.exe",
            "AppData/Roaming/stack/config.yaml",
            "AppData/Roaming/stack/upload/credentials.json",
        ],
    },
];
const PROGRAMS_ON_EVERY_SYSTEM: [Folder; 3] = [
    Folder {
        caches: &[
            ".opam/download-cache/md5",
            ".opam/download-cache/sha256",
            ".opam/download-cache/sha512",
        ],
        stays: &[
            ".opam/config",
            ".opam/default/.opam-switch/sources/mine/.git/HEAD",
            ".opam/default/bin/dune",
            ".opam/download-cache/git/objects/pack/one.pack",
            ".opam/plugins/opam-dune/letter",
            ".opam/repo/repos-config",
        ],
    },
    Folder {
        caches: &[".gem/specs"],
        stays: &[".gem/ruby/3.4.0/bin/rails"],
    },
    Folder {
        caches: &[".nuget/packages"],
        stays: &[
            ".dotnet/tools/.store/tool/1.0.0/tool.dll",
            ".dotnet/tools/tool",
        ],
    },
];
const PROGRAMS_ON_LINUX_AND_MACOS: [Folder; 4] = [
    Folder {
        caches: &[".rbenv/cache/ruby-3.4.1.tar.gz"],
        stays: &[
            ".rbenv/plugins/mine/run",
            ".rbenv/shims/ruby",
            ".rbenv/versions/3.4.1/bin/ruby",
        ],
    },
    Folder {
        caches: &[".cabal/packages", ".cache/cabal"],
        stays: &[
            ".cabal/bin/tool",
            ".cabal/store/ghc-9.12/tool/bin/tool",
            ".config/cabal/config",
            ".local/state/cabal/store/ghc-9.12/tool/bin/tool",
        ],
    },
    Folder {
        caches: &[".stack/pantry"],
        stays: &[
            ".stack/programs/x86_64-linux/ghc-9.12/bin/ghc",
            ".stack/snapshots/x86_64-linux/1a2b/lib/one.a",
        ],
    },
    Folder {
        caches: &[
            ".local/share/NuGet/http-cache",
            ".local/share/NuGet/plugin-cache",
            ".local/share/NuGet/plugins-cache",
            ".local/share/NuGet/v3-cache",
        ],
        stays: &[
            ".local/share/MicrosoftCredentialProvider/SessionTokenCache.dat",
            ".local/share/NuGet/other/entry",
        ],
    },
];
const PROGRAMS_ON_WINDOWS: [Folder; 1] = [Folder {
    caches: &[
        "AppData/Local/opam/download-cache/md5",
        "AppData/Local/opam/download-cache/sha256",
        "AppData/Local/opam/download-cache/sha512",
    ],
    stays: &[
        "AppData/Local/opam/default/bin/dune.exe",
        "AppData/Local/opam/download-cache/git/objects/pack/one.pack",
        "AppData/Local/opam/repo/repos-config",
    ],
}];
const PACKAGES_OF_R: [(System, Folder); 3] = [
    (
        System::Linux,
        Folder {
            caches: &[".cache/R/renv/cache"],
            stays: &[
                ".cache/R/renv/cellar/mine_1.0.tar.gz",
                ".cache/R/renv/source/repository/one_1.0.tar.gz",
                "Projects/study/renv.lock",
            ],
        },
    ),
    (
        System::MacOs,
        Folder {
            caches: &["Library/Caches/org.R-project.R/R/renv/cache"],
            stays: &["Library/Caches/org.R-project.R/R/renv/cellar/mine_1.0.tar.gz"],
        },
    ),
    (
        System::Windows,
        Folder {
            caches: &["AppData/Local/R/cache/R/renv/cache"],
            stays: &[
                "AppData/Local/R/cache/R/renv/cellar/mine_1.0.tar.gz",
                "AppData/Local/R/win-library/4.5/one/DESCRIPTION",
            ],
        },
    ),
];

#[test]
fn credentials_and_work_beside_the_caches_of_languages_stay() {
    check_each(&SYSTEMS, &CREDENTIALS_ON_EVERY_SYSTEM);
    check_each(&LINUX_AND_MACOS, &CREDENTIALS_ON_LINUX_AND_MACOS);
    check_each(&[System::Linux], &CREDENTIALS_ON_LINUX);
    check_each(&[System::MacOs], &CREDENTIALS_ON_MACOS);
    check_each(&[System::Windows], &CREDENTIALS_ON_WINDOWS);
}

#[test]
fn programs_and_compilers_beside_the_caches_of_languages_stay() {
    check_each(&SYSTEMS, &PROGRAMS_ON_EVERY_SYSTEM);
    check_each(&LINUX_AND_MACOS, &PROGRAMS_ON_LINUX_AND_MACOS);
    check_each(&[System::Windows], &PROGRAMS_ON_WINDOWS);
}

#[test]
fn what_a_person_gave_to_renv_stays_beside_its_cache() {
    for (system, folder) in PACKAGES_OF_R {
        check_each(&[system], &[folder]);
    }
}
