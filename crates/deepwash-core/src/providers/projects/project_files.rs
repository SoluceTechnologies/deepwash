use super::file_names::FileName::{self, EndsWith, FolderEndsWith, Is};
use super::file_names::holds_any;
use crate::platform::DirEntryMeta;

pub const NODE: &[FileName] = &[Is("package.json")];
pub const CARGO_OR_MAVEN: &[FileName] = &[Is("Cargo.toml"), Is("pom.xml")];
pub const PYTHON: &[FileName] = &[
    Is("pyproject.toml"),
    Is("setup.py"),
    Is("setup.cfg"),
    Is("requirements.txt"),
    Is("Pipfile"),
    Is("tox.ini"),
    Is("tox.toml"),
    Is("noxfile.py"),
];
pub const GRADLE: &[FileName] = &[
    Is("build.gradle"),
    Is("build.gradle.kts"),
    Is("settings.gradle"),
    Is("settings.gradle.kts"),
];
pub const COMPOSER_WITH_LOCK: &[FileName] = &[Is("composer.json"), Is("composer.lock")];
pub const DOTNET: &[FileName] = &[
    EndsWith(".csproj"),
    EndsWith(".fsproj"),
    EndsWith(".vbproj"),
];
pub const DART: &[FileName] = &[Is("pubspec.yaml")];
pub const ZIG: &[FileName] = &[Is("build.zig")];
pub const SWIFT: &[FileName] = &[Is("Package.swift")];
pub const COCOAPODS: &[FileName] = &[Is("Podfile")];
pub const XCODE: &[FileName] = &[
    FolderEndsWith(".xcodeproj"),
    FolderEndsWith(".xcworkspace"),
    Is("Package.swift"),
];
pub const TERRAFORM: &[FileName] = &[EndsWith(".tf"), EndsWith(".tf.json"), EndsWith(".tofu")];
pub const TERRAGRUNT: &[FileName] = &[Is("terragrunt.hcl"), Is("terragrunt.stack.hcl")];
pub const MIX: &[FileName] = &[Is("mix.exs")];
pub const MIX_REBAR_OR_DUNE: &[FileName] = &[Is("mix.exs"), Is("rebar.config"), Is("dune-project")];
pub const STACK: &[FileName] = &[Is("stack.yaml"), Is("package.yaml"), EndsWith(".cabal")];
pub const CABAL: &[FileName] = &[Is("cabal.project"), EndsWith(".cabal")];
pub const OTHER: &[FileName] = &[
    Is("composer.json"),
    Is("go.mod"),
    Is("CMakeLists.txt"),
    Is("Gemfile"),
];

pub const NODE_LOCKS: &[FileName] = &[
    Is("package-lock.json"),
    Is("npm-shrinkwrap.json"),
    Is("yarn.lock"),
    Is("pnpm-lock.yaml"),
    Is("bun.lock"),
    Is("bun.lockb"),
];
pub const PYTHON_LOCKS: &[FileName] = &[
    Is("uv.lock"),
    Is("poetry.lock"),
    Is("Pipfile.lock"),
    Is("pdm.lock"),
    Is("pylock.toml"),
];

const EVERY_ECOSYSTEM: &[&[FileName]] = &[
    NODE,
    CARGO_OR_MAVEN,
    PYTHON,
    GRADLE,
    DOTNET,
    DART,
    ZIG,
    SWIFT,
    COCOAPODS,
    XCODE,
    TERRAFORM,
    TERRAGRUNT,
    MIX_REBAR_OR_DUNE,
    STACK,
    CABAL,
    OTHER,
];

pub fn is_project(listing: &[DirEntryMeta]) -> bool {
    EVERY_ECOSYSTEM
        .iter()
        .any(|names| holds_any(listing, names))
}

pub fn find_unread_project_file(listing: &[DirEntryMeta]) -> Option<&DirEntryMeta> {
    let locks = [NODE_LOCKS, PYTHON_LOCKS, COMPOSER_WITH_LOCK];
    let mut unread = listing.iter().filter(|entry| !entry.meta.was_asked());
    unread.find(|entry| {
        let mut names = EVERY_ECOSYSTEM.iter().chain(&locks).copied().flatten();
        names.any(|name| name.names(entry))
    })
}
