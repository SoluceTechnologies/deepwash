use std::collections::BTreeSet;

use super::{SYSTEMS, open_home};
use crate::providers::caches::tests::fixtures::{Workshop, read_book, write_rule};
use crate::rules::{Component, Place, RuleBook};

const WHERE_IT_LEADS: &str = "Projects";
const ONLY_THIS_TOOL_MAKES: [(&str, &str, &str); 1] = [(
    "npm_config_cache",
    "_cacache",
    "the name that npm gives to the store of its library cacache, and no other program uses it",
)];
const FOLDERS_OF_A_PERSON: [&str; 12] = [
    "artifacts",
    "cache",
    "caches",
    "downloads",
    "gen",
    "git",
    "pkg/mod/graph",
    "registry/src",
    "src",
    "v1",
    "v6",
    "wrapper/dists",
];
const TOOLS_WHOSE_VARIABLE_IS_NOT_FOLLOWED: [(&str, &[&str]); 40] = [
    ("BUNDLE_USER_HOME", &["config"]),
    ("CABAL_DIR", &["config", "packages"]),
    ("CARGO_HOME", &[".package-cache"]),
    ("CLAUDE_CONFIG_DIR", &["debug", "projects"]),
    ("CODEX_HOME", &["auth.json", "log"]),
    ("COMPOSER_CACHE_DIR", &["files", "repo", "vcs"]),
    ("COMPOSER_HOME", &["auth.json"]),
    ("COREPACK_HOME", &["lastKnownGood.json"]),
    ("DENO_DIR", &["dep_analysis_cache_v2"]),
    ("GOCACHE", &["README", "trim.txt"]),
    ("GOLANGCI_LINT_CACHE", &["README", "trim.txt"]),
    ("GOPATH", &[]),
    ("GRADLE_USER_HOME", &["daemon"]),
    ("HELM_CACHE_HOME", &["content", "repository"]),
    ("HEX_HOME", &["hex.config", "packages"]),
    ("HF_HOME", &["hub", "token"]),
    ("HF_HUB_CACHE", &["CACHEDIR.TAG"]),
    ("HOMEBREW_CACHE", &["api"]),
    ("JULIA_DEPOT_PATH", &["compiled"]),
    ("KUBECACHEDIR", &["discovery", "http"]),
    ("LLAMA_CACHE", &[]),
    ("MINIKUBE_HOME", &["machines"]),
    ("MISE_CACHE_DIR", &["node"]),
    ("NUGET_PACKAGES", &[]),
    ("NVM_DIR", &["nvm.sh"]),
    ("OLLAMA_MODELS", &["blobs", "manifests"]),
    ("OPAMROOT", &["config", "download-cache"]),
    ("PLAYWRIGHT_BROWSERS_PATH", &[".links"]),
    ("PRE_COMMIT_HOME", &[".lock", "README", "db.db"]),
    ("PUB_CACHE", &["hosted-hashes"]),
    ("PYENV_ROOT", &["shims", "versions"]),
    ("RBENV_ROOT", &["shims", "versions"]),
    (
        "RUSTUP_HOME",
        &["settings.toml", "toolchains", "update-hashes"],
    ),
    ("STACK_ROOT", &["config.yaml", "pantry"]),
    ("TF_PLUGIN_CACHE_DIR", &["registry.terraform.io"]),
    ("TORCH_HOME", &["hub"]),
    ("UPM_CACHE_ROOT", &["db", "packages"]),
    ("VAGRANT_HOME", &["boxes", "tmp"]),
    ("YARN_CACHE_FOLDER", &[]),
    ("YARN_GLOBAL_FOLDER", &["metadata", "telemetry.json"]),
];

struct Moved<'book> {
    variable: &'static str,
    below: String,
    place: &'book Place,
}

fn list_moved_places(book: &'static RuleBook) -> Vec<Moved<'static>> {
    let places = book.iterate().flat_map(|rule| &rule.places);
    let moved = places.filter_map(|place| {
        let moved_by = place.moved_by.as_ref()?;
        let below = place.pattern.list_components_below(&moved_by.replaces)?;
        let names = below.iter().map(|component| match component {
            Component::Name(name) => name.as_str(),
            Component::Wildcard => "*",
        });
        Some(Moved {
            variable: &moved_by.variable,
            below: names.collect::<Vec<_>>().join("/"),
            place,
        })
    });
    moved.collect()
}

fn is_only_of_the_tool(variable: &str, below: &str) -> bool {
    let mut known = ONLY_THIS_TOOL_MAKES.iter();
    known.any(|(name, path, _)| *name == variable && *path == below)
}

fn plant_what_a_person_has(home: &Workshop, book: &'static RuleBook) -> BTreeSet<String> {
    let moved = list_moved_places(book).into_iter();
    let unknown = moved.filter(|moved| !is_only_of_the_tool(moved.variable, &moved.below));
    let unknown = unknown.map(|moved| moved.below.replace('*', "work"));
    let folders = FOLDERS_OF_A_PERSON.map(String::from).into_iter();
    let files = folders.chain(unknown).chain([String::new()]);
    let files = files.map(|folder| format!("{WHERE_IT_LEADS}/{folder}/letter").replace("//", "/"));
    files.inspect(|file| drop(home.write(file))).collect()
}

fn find_files_of_a_person_that_go(book: &'static RuleBook) -> Vec<String> {
    let mut found = Vec::new();
    for moved in list_moved_places(book) {
        let mut home = Workshop::with_book(book, moved.place.system);
        let files = plant_what_a_person_has(&home, book);
        for name in &moved.place.proof {
            let proof = format!("{WHERE_IT_LEADS}/{name}");
            if !home.path(&proof).exists() {
                home.write(&proof);
            }
        }
        let of_the_tool = format!("{WHERE_IT_LEADS}/{}", moved.below.replace('*', "made-up"));
        home.write(&format!("{of_the_tool}/entry"));
        home.variables = vec![(moved.variable, home.path(WHERE_IT_LEADS).into())];
        let offered = home.list_found();
        if !offered.contains(&of_the_tool) {
            found.push(format!("{}: {of_the_tool} is missing", moved.variable));
        }
        let goes = |file: &&String| {
            let mut offered = offered.iter();
            offered.any(|folder| file.starts_with(&format!("{folder}/")) || *file == folder)
        };
        let gone = files.iter().filter(goes);
        found.extend(gone.map(|file| format!("{}: {file} goes", moved.variable)));
    }
    found
}

#[test]
fn a_rule_follows_a_variable_only_to_a_folder_that_its_tool_alone_makes() {
    let moved = list_moved_places(RuleBook::load().unwrap());
    for moved in &moved {
        let Moved {
            variable, below, ..
        } = moved;
        assert!(
            is_only_of_the_tool(variable, below),
            "'{below}' below {variable} may be a folder of a person. Name a folder that no other \
             program and no person makes, and add it to ONLY_THIS_TOOL_MAKES with its reason, or \
             remove 'moved_by'"
        );
    }
    for (variable, below, _) in ONLY_THIS_TOOL_MAKES {
        let mut moved = moved.iter();
        let is_used = moved.any(|moved| moved.variable == variable && moved.below == below);
        assert!(is_used, "no rule needs {variable} {below}");
    }
}

#[test]
fn no_file_of_a_person_goes_where_a_variable_leads() {
    let book = RuleBook::load().unwrap();
    assert!(!list_moved_places(book).is_empty());
    assert_eq!(find_files_of_a_person_that_go(book), Vec::<String>::new());
}

#[test]
fn a_rule_that_follows_a_variable_to_a_folder_of_a_person_is_found() {
    for (path, folder) in [
        ("~/go/pkg/mod", "~/go"),
        ("~/.tool/v1/*", "~/.tool"),
        ("~/.tool/git", "~/.tool"),
        ("~/.tool/made by nobody else", "~/.tool"),
    ] {
        let lines = format!(
            "paths.linux = ['{path}']\nproof = ['.tool']
moved_by = {{ variable = 'TOOL_HOME', replaces = {{ linux = '{folder}' }} }}"
        );
        let book = read_book(&[write_rule("wrong", &lines)]);
        let found = find_files_of_a_person_that_go(book);
        assert!(
            found.iter().any(|found| found.ends_with("letter goes")),
            "{path}: {found:?}"
        );
    }
}

#[test]
fn a_variable_that_no_rule_follows_offers_nothing_even_where_its_tool_wrote() {
    for system in SYSTEMS {
        for (variable, written_by_the_tool) in TOOLS_WHOSE_VARIABLE_IS_NOT_FOLLOWED {
            let mut home = open_home(system);
            plant_what_a_person_has(&home, home.rules);
            for name in written_by_the_tool {
                home.write(&format!("{WHERE_IT_LEADS}/{name}"));
            }
            home.variables = vec![(variable, home.path(WHERE_IT_LEADS).into())];
            assert!(home.list_found().is_empty(), "{system:?} {variable}");
        }
    }
    assert!(
        list_moved_places(RuleBook::load().unwrap())
            .iter()
            .all(|moved| {
                let mut unfollowed = TOOLS_WHOSE_VARIABLE_IS_NOT_FOLLOWED.iter();
                unfollowed.all(|(variable, _)| *variable != moved.variable)
            })
    );
}
