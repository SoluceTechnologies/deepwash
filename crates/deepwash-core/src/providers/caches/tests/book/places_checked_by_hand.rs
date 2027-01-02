pub const PLACES_CHECKED_BY_HAND: &[(&str, &str)] = &[
    (
        "%LOCALAPPDATA%/ms-playwright",
        "the browsers that Playwright downloads, one folder for each, and its list of links to them",
    ),
    (
        "~/.yarn/berry/metadata/npm",
        "the lists of versions that Yarn reads from the registry of npm",
    ),
    (
        "%LOCALAPPDATA%/Yarn/Berry/metadata/npm",
        "the lists of versions that Yarn reads from the registry of npm",
    ),
    (
        "%LOCALAPPDATA%/Yarn/Cache/v6",
        "the packages that Yarn 1 downloads, beside no program: 'yarn global' installs into 'Data'",
    ),
    (
        "%LOCALAPPDATA%/node/corepack/v1",
        "the versions of pnpm and Yarn that Corepack downloads. The chosen versions are in lastKnownGood.json, beside it",
    ),
    (
        "~/.nvm/.cache/bin/*",
        "the archives of Node.js that nvm downloads. The installed versions are in ~/.nvm/versions",
    ),
    (
        "~/.nvm/.cache/src/*",
        "the sources of Node.js that nvm downloads. The installed versions are in ~/.nvm/versions",
    ),
    (
        "%LOCALAPPDATA%/pypoetry/Cache/cache/repositories",
        "what Poetry read from the indexes of packages. The environments are in 'virtualenvs', beside 'cache'",
    ),
    (
        "%LOCALAPPDATA%/pypoetry/Cache/artifacts",
        "the packages that Poetry downloads. The environments are in 'virtualenvs', beside it",
    ),
    (
        "~/.cargo/registry/src",
        "the sources that Cargo unpacks from registry/cache, which Cargo.lock names with their checksums",
    ),
    (
        "~/.cargo/git/checkouts",
        "the sources that Cargo takes out of git/db, one folder for each commit",
    ),
    (
        "~/.cargo/git/db",
        "the copies of the Git repositories that projects depend on, which Cargo fetches again",
    ),
    (
        "~/.rustup/downloads",
        "the archives of toolchains during an installation, named by their hash. The installed ones are in 'toolchains'",
    ),
    (
        "%LOCALAPPDATA%/go-build",
        "what the go command compiled, and the values that its fuzzing found, which its page calls a temporary loss",
    ),
    (
        "~/go/pkg/mod",
        "the modules that the go command downloads and makes read-only. The installed programs are in ~/go/bin",
    ),
    (
        "%LOCALAPPDATA%/golangci-lint",
        "the results of golangci-lint for each package",
    ),
    (
        "%LOCALAPPDATA%/vcpkg/archives",
        "the packages that vcpkg built, as archives",
    ),
    (
        "%APPDATA%/vcpkg/archives",
        "the packages that vcpkg built, as archives, when the other place cannot be used",
    ),
    (
        "~/.arduino15/staging",
        "the archives that the Arduino tools download. The installed platforms are in 'packages', beside it",
    ),
    (
        "%LOCALAPPDATA%/Arduino15/staging",
        "the archives that the Arduino tools download. The installed platforms are in 'packages', beside it",
    ),
    (
        "%LOCALAPPDATA%/arduino",
        "the compiled cores and sketches of arduino-cli. The sketches themselves are in the folder of documents",
    ),
    (
        "~/.gradle/wrapper/dists",
        "the versions of Gradle that the wrapper of each project downloads. Passwords are in gradle.properties, elsewhere in ~/.gradle",
    ),
    (
        "~/.m2/repository",
        "the downloads of Maven, and what a person installed there by hand. It may be the only copy, so the rule is data",
    ),
    (
        "%LOCALAPPDATA%/Coursier/Cache/v1",
        "the dependencies that Coursier downloads, by address",
    ),
    (
        "~/Library/Developer/Xcode/DerivedData/*",
        "the indexes, logs and build products of each project. The archives are in 'Archives', beside it",
    ),
    (
        "~/.pub-cache/git",
        "the repositories that Dart packages come from. The activated programs are in 'global_packages' and 'bin', beside it",
    ),
    (
        "~/.pub-cache/hosted",
        "the Dart packages that were downloaded. The activated programs are in 'global_packages' and 'bin', beside it",
    ),
    (
        "%LOCALAPPDATA%/Pub/Cache/git",
        "the repositories that Dart packages come from. The activated programs are in 'global_packages' and 'bin', beside it",
    ),
    (
        "%LOCALAPPDATA%/Pub/Cache/hosted",
        "the Dart packages that were downloaded. The activated programs are in 'global_packages' and 'bin', beside it",
    ),
    (
        "~/.expo/expo-go",
        "the answers of the servers that the Expo tool keeps. The session is in state.json, beside it",
    ),
    (
        "~/.config/nvm/.cache/bin/*",
        "the archives of Node.js that nvm downloads, where XDG_CONFIG_HOME was set when it was installed",
    ),
    (
        "~/.config/nvm/.cache/src/*",
        "the sources of Node.js that nvm downloads, where XDG_CONFIG_HOME was set when it was installed",
    ),
    (
        "~/.local/share/Trash",
        "what a person threw away. It may be the only copy, so the rule is data",
    ),
    (
        "~/.Trash",
        "what a person threw away. It may be the only copy, so the rule is data",
    ),
    (
        "~/.gem/specs",
        "the lists of gems that RubyGems reads from its sources. The keys are in ~/.gem/credentials, and the installed gems in ~/.gem/ruby",
    ),
    (
        "~/.nuget/packages",
        "the packages that NuGet unpacks and that projects use from here. The settings with their keys are in ~/.nuget/NuGet, beside it",
    ),
    (
        "~/.hex/packages",
        "the packages that Hex downloads. The keys of the account are in hex.config, beside it",
    ),
    (
        "~/.opam/download-cache/md5",
        "the archives that opam downloads, by checksum. The folder 'git' beside it is used by the switches and stays",
    ),
    (
        "~/.opam/download-cache/sha256",
        "the archives that opam downloads, by checksum. The folder 'git' beside it is used by the switches and stays",
    ),
    (
        "~/.opam/download-cache/sha512",
        "the archives that opam downloads, by checksum. The folder 'git' beside it is used by the switches and stays",
    ),
    (
        "%LOCALAPPDATA%/opam/download-cache/md5",
        "the archives that opam downloads, by checksum. The folder 'git' beside it is used by the switches and stays",
    ),
    (
        "%LOCALAPPDATA%/opam/download-cache/sha256",
        "the archives that opam downloads, by checksum. The folder 'git' beside it is used by the switches and stays",
    ),
    (
        "%LOCALAPPDATA%/opam/download-cache/sha512",
        "the archives that opam downloads, by checksum. The folder 'git' beside it is used by the switches and stays",
    ),
    (
        "%LOCALAPPDATA%/Composer/files",
        "the archives of packages that Composer downloads. The keys are in %APPDATA%/Composer",
    ),
    (
        "%LOCALAPPDATA%/Composer/repo",
        "the lists of packages that Composer reads. The keys are in %APPDATA%/Composer",
    ),
    (
        "%LOCALAPPDATA%/Composer/vcs",
        "the copies of repositories that Composer clones. A project that came from one holds its own copy",
    ),
    (
        "~/.cabal/packages",
        "the packages and the index that Cabal downloads, in the old layout. The installed programs are in 'bin' and 'store', beside it",
    ),
    (
        "~/.stack/pantry",
        "the index and the sources that Stack downloads. The key for uploads is in 'upload', and the compilers are in 'programs', beside it",
    ),
    (
        "%APPDATA%/stack/pantry",
        "the index and the sources that Stack downloads. The key for uploads is in 'upload', beside it",
    ),
    (
        "~/.cpan/sources",
        "the archives that CPAN downloads. What a person changed by hand is in 'build', beside it, which no rule names",
    ),
    (
        "~/.julia/compiled",
        "what Julia compiled of each package. The work of the person is in 'dev' and 'environments', beside it",
    ),
    (
        "%LOCALAPPDATA%/JetBrains/*/log",
        "the logs of each version. The local history and the caches that it needs are beside it",
    ),
    (
        "~/.local/share/zed/logs/*",
        "the logs of Zed. Its database is in 'db', beside 'logs'",
    ),
    (
        "%LOCALAPPDATA%/Zed/logs/*",
        "the logs of Zed. Its database is in 'db', beside 'logs'",
    ),
    (
        "%LOCALAPPDATA%/Sublime Text",
        "the caches and the index of Sublime Text. The session and the settings are in %APPDATA%",
    ),
];
