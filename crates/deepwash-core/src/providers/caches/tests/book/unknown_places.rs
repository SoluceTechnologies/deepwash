use super::places::{Part, list_places, split_below_home};
use super::{SYSTEMS, load_book, read_wrong_rule};
use crate::rules::RuleBook;

const PLACES_CHECKED_BY_HAND: [(&str, &str); 34] = [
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
];
const FOLDERS_OF_CACHES_AND_LOGS: [&[&str]; 3] =
    [&[".cache"], &["Library", "Caches"], &["Library", "Logs"]];
const WORD_OF_A_CACHE: &str = "cache";
const WHAT_TO_CHECK: &str = "is no known cache folder. Open the source of the rule, and check that \
    the program makes again everything in this folder, and that no setting, login, history, \
    download or work of a person is kept there. Then add the path to PLACES_CHECKED_BY_HAND in \
    providers/caches/tests/book/unknown_places.rs, with what the folder holds";

fn is_a_known_cache(parts: &[Part]) -> bool {
    let is_below = |folder: &&[&str]| {
        let names = folder.iter().map(|name| Part::Name(name.to_string()));
        parts.len() > folder.len() && parts.iter().zip(names).all(|(part, name)| *part == name)
    };
    let mut names = parts.iter().rev().filter_map(|part| match part {
        Part::Name(name) => Some(name.to_ascii_lowercase()),
        Part::Any => None,
    });
    FOLDERS_OF_CACHES_AND_LOGS.iter().any(is_below)
        || names
            .next()
            .is_some_and(|name| name.contains(WORD_OF_A_CACHE))
}

fn find_places_to_check(book: &RuleBook, checked: &[(&str, &str)]) -> Vec<String> {
    let mut found = Vec::new();
    let mut unused: Vec<&str> = checked.iter().map(|(path, _)| *path).collect();
    for system in SYSTEMS {
        for rule in book.iterate_for(system) {
            for place in list_places(rule, system) {
                if is_a_known_cache(&split_below_home(&place.pattern)) {
                    continue;
                }
                let path = place.pattern.to_string();
                unused.retain(|checked| *checked != path);
                if checked.iter().all(|(checked, _)| *checked != path) {
                    found.push(format!("{system:?} {}: '{path}' {WHAT_TO_CHECK}", rule.id));
                }
            }
        }
    }
    let unused = unused.into_iter();
    found.extend(unused.map(|path| format!("no rule needs '{path}' in this list. Remove it")));
    found
}

#[test]
fn every_place_that_is_no_known_cache_was_checked_by_hand() {
    let found = find_places_to_check(load_book(), &PLACES_CHECKED_BY_HAND);
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_place_that_nobody_checked_is_found() {
    for (system, path) in [
        ("linux", "~/.config/Code/*"),
        ("linux", "~/.config/Code/User/workspaceStorage"),
        ("linux", "~/.config/obsidian"),
        ("linux", "~/.config/thorium"),
        ("linux", "~/.minecraft/saves"),
        ("linux", "~/.local/share/evolution/*"),
        ("linux", "~/.claude/projects"),
        ("linux", "~/.cargo/*"),
        ("macos", "~/Library/Developer/Xcode/Archives"),
        ("windows", "%APPDATA%/Microsoft/Signatures"),
        ("windows", "%LOCALAPPDATA%/Microsoft/Outlook"),
    ] {
        let book = read_wrong_rule(&format!(
            "paths.{system} = ['{path}']\nskip_if_running = ['tool']"
        ));
        let found = find_places_to_check(book, &[]);
        assert_eq!(found.len(), 1, "{path}: {found:?}");
        assert!(found[0].contains(path) && found[0].contains("Open the source"));
        assert!(find_places_to_check(book, &[(path, "made up")]).is_empty());
    }
}

#[test]
fn a_known_cache_needs_no_entry_and_an_entry_without_a_place_is_found() {
    for path in [
        "~/.cache/tool/pages/*",
        "~/.tool/*/Code Cache",
        "~/.tool/_cacache/*/*",
    ] {
        let book = read_wrong_rule(&format!("paths.linux = ['{path}']"));
        assert!(find_places_to_check(book, &[]).is_empty(), "{path}");
        let found = find_places_to_check(book, &[(path, "made up")]);
        assert_eq!(found.len(), 1, "{path}: {found:?}");
    }
}
