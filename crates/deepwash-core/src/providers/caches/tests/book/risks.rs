use super::load_book;
use crate::model::Risk;

const SAFE: &[&str] = &[
    "android-build-cache",
    "android-studio-logs",
    "apk-cache-clean",
    "apt-clean",
    "arduino-cache",
    "bundler-cache",
    "cargo-registry-cache",
    "chrome-cache",
    "cocoapods-cache",
    "composer-cache",
    "corepack-cache",
    "cpan-sources",
    "deno-cache",
    "dnf-clean",
    "expo-cache",
    "go-module-cache",
    "golangci-lint-cache",
    "hex-cache",
    "jetbrains-logs",
    "node-gyp-cache",
    "npm-cache",
    "nuget-http-cache",
    "nvm-cache",
    "opam-cache",
    "pacman-cache",
    "pip-cache",
    "pnpm-cache",
    "pnpm-store-prune",
    "poetry-cache",
    "prisma-engines",
    "pyenv-cache",
    "rbenv-cache",
    "rpm-ostree-clean",
    "rubygems-cache",
    "rustup-downloads",
    "slack-cache",
    "sublime-text-cache",
    "visual-studio-cache",
    "vscode-cache",
    "vscode-downloads",
    "vscodium-cache",
    "zed-cache",
    "zed-logs",
    "zypper-clean",
];
const COSTLY: &[&str] = &[
    "bazel-cache",
    "bun-cache",
    "cabal-cache",
    "ccache-cache",
    "component-store",
    "coursier-cache",
    "cypress-browsers",
    "electron-downloads",
    "flatpak-unused",
    "flatpak-unused-user",
    "go-build-cache",
    "gradle-cache",
    "journal-vacuum",
    "julia-compiled",
    "nix-garbage",
    "nuget-packages",
    "pre-commit-cache",
    "pub-cache",
    "puppeteer-browsers",
    "sccache-cache",
    "stack-cache",
    "uv-cache-clean",
    "vcpkg-cache",
    "xcode-derived-data",
    "yarn-berry-cache",
    "yarn-cache",
    "zig-cache",
];
const DATA: &[&str] = &[
    "maven-repository",
    "playwright-browsers",
    "recycle-bin",
    "renv-cache",
    "snap-old-revisions",
    "trash",
];

#[test]
fn every_rule_has_the_risk_that_was_decided() {
    for (risk, expected) in [
        (Risk::Safe, SAFE),
        (Risk::Costly, COSTLY),
        (Risk::Data, DATA),
    ] {
        let rules = load_book().iterate().filter(|rule| rule.risk == risk);
        let mut found: Vec<&str> = rules.map(|rule| rule.id.as_str()).collect();
        found.sort_unstable();
        assert_eq!(found, expected, "{risk:?}");
    }
}
