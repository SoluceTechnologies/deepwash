use super::install_records::NODE_RECORDS;
use super::project_files::{
    CABAL, CARGO_OR_MAVEN, COCOAPODS, COMPOSER_WITH_LOCK, DART, DOTNET, GRADLE, MIX,
    MIX_REBAR_OR_DUNE, NODE, NODE_LOCKS, PYTHON_LOCKS, STACK, SWIFT, TERRAFORM, TERRAGRUNT, XCODE,
    ZIG,
};
use super::rule::Marker::{
    AllBeside, AnyBeside, CacheTagInside, FileInside, ProjectAround, ProjectBeside,
};
use super::rule::Rule;
use crate::model::Risk;

const DOWNLOADED_SOURCES: &str =
    "its packages have to be downloaded again, and changes made to them would be lost";

const MADE_IN_AN_ENVIRONMENT: &[&str] = &[
    "bin",
    "Scripts",
    "include",
    "Include",
    "lib",
    "Lib",
    "lib64",
    "lib_pypy",
    "lib-python",
    "site-packages",
    "Library",
    "share",
    "etc",
    "man",
    "pyvenv.cfg",
    "pip-selfcheck.json",
    "CACHEDIR.TAG",
];

const REBUILT: Rule = Rule {
    folders: &[],
    kind: "build output",
    marker: ProjectBeside,
    must_be_ignored: false,
    risk: Risk::Safe,
    caution: None,
    lock_files: &[],
    install_records: &[],
    made_by_its_tools: &[],
};

pub static RULES: &[Rule] = &[
    Rule {
        folders: &["node_modules"],
        kind: "Node.js packages",
        marker: AnyBeside(NODE),
        lock_files: NODE_LOCKS,
        install_records: NODE_RECORDS,
        ..REBUILT
    },
    Rule {
        folders: &[
            ".next",
            ".nuxt",
            ".output",
            ".turbo",
            ".parcel-cache",
            ".svelte-kit",
            ".astro",
            ".angular",
            ".expo",
        ],
        kind: "web build output",
        marker: AnyBeside(NODE),
        ..REBUILT
    },
    Rule {
        folders: &["target"],
        kind: "Cargo or Maven build output",
        marker: AnyBeside(CARGO_OR_MAVEN),
        ..REBUILT
    },
    Rule {
        folders: &[".venv", "venv"],
        kind: "Python environment",
        marker: FileInside("pyvenv.cfg"),
        lock_files: PYTHON_LOCKS,
        made_by_its_tools: MADE_IN_AN_ENVIRONMENT,
        ..REBUILT
    },
    Rule {
        folders: &[".tox", ".nox"],
        kind: "Python test environments",
        marker: ProjectAround,
        lock_files: PYTHON_LOCKS,
        ..REBUILT
    },
    Rule {
        folders: &["__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache"],
        kind: "Python cache",
        marker: ProjectAround,
        ..REBUILT
    },
    Rule {
        folders: &["build", ".gradle", ".cxx"],
        kind: "Gradle build output",
        marker: AnyBeside(GRADLE),
        ..REBUILT
    },
    Rule {
        folders: &["dist", "build", "coverage"],
        marker: ProjectBeside,
        must_be_ignored: true,
        ..REBUILT
    },
    Rule {
        folders: &["vendor"],
        kind: "Composer packages",
        marker: AllBeside(COMPOSER_WITH_LOCK),
        risk: Risk::Costly,
        caution: Some(DOWNLOADED_SOURCES),
        ..REBUILT
    },
    Rule {
        folders: &["bin", "obj"],
        kind: ".NET build output",
        marker: AnyBeside(DOTNET),
        ..REBUILT
    },
    Rule {
        folders: &[".dart_tool"],
        kind: "Dart build output",
        marker: AnyBeside(DART),
        ..REBUILT
    },
    Rule {
        folders: &[".zig-cache", "zig-out"],
        kind: "Zig build output",
        marker: AnyBeside(ZIG),
        ..REBUILT
    },
    Rule {
        folders: &[".build"],
        kind: "Swift build output",
        marker: AnyBeside(SWIFT),
        ..REBUILT
    },
    Rule {
        folders: &["Pods"],
        kind: "CocoaPods packages",
        marker: AnyBeside(COCOAPODS),
        risk: Risk::Costly,
        caution: Some(DOWNLOADED_SOURCES),
        ..REBUILT
    },
    Rule {
        folders: &["DerivedData"],
        kind: "Xcode build output",
        marker: AnyBeside(XCODE),
        ..REBUILT
    },
    Rule {
        folders: &[".terraform"],
        kind: "Terraform providers and modules",
        marker: AnyBeside(TERRAFORM),
        risk: Risk::Costly,
        caution: Some(
            "its providers have to be downloaded again, and it remembers the selected workspace",
        ),
        ..REBUILT
    },
    Rule {
        folders: &[".terragrunt-cache"],
        kind: "Terragrunt working copies",
        marker: AnyBeside(TERRAGRUNT),
        risk: Risk::Data,
        caution: Some("a Terraform state kept on this computer may only exist there"),
        ..REBUILT
    },
    Rule {
        folders: &["_build"],
        kind: "Elixir, Erlang or OCaml build output",
        marker: AnyBeside(MIX_REBAR_OR_DUNE),
        ..REBUILT
    },
    Rule {
        folders: &["deps"],
        kind: "Elixir packages",
        marker: AnyBeside(MIX),
        risk: Risk::Costly,
        caution: Some(DOWNLOADED_SOURCES),
        ..REBUILT
    },
    Rule {
        folders: &[".stack-work"],
        kind: "Haskell build output",
        marker: AnyBeside(STACK),
        ..REBUILT
    },
    Rule {
        folders: &["dist-newstyle"],
        kind: "Haskell build output",
        marker: AnyBeside(CABAL),
        ..REBUILT
    },
];

pub static EXTRA_NAME: Rule = Rule {
    kind: "folder name you added",
    must_be_ignored: true,
    ..REBUILT
};

pub static TAGGED_CACHE: Rule = Rule {
    kind: "cache with a CACHEDIR.TAG file",
    marker: CacheTagInside,
    risk: Risk::Costly,
    caution: Some("only its CACHEDIR.TAG file says that it can be rebuilt"),
    ..REBUILT
};
