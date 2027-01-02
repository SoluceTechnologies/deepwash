use super::load_book;
use crate::model::Risk;

const SAFE: [&str; 29] = [
    "android-build-cache",
    "android-studio-logs",
    "apk-cache-clean",
    "apt-clean",
    "arduino-cache",
    "cargo-registry-cache",
    "chrome-cache",
    "cocoapods-cache",
    "corepack-cache",
    "deno-cache",
    "dnf-clean",
    "expo-cache",
    "go-module-cache",
    "golangci-lint-cache",
    "node-gyp-cache",
    "npm-cache",
    "nvm-cache",
    "pacman-cache",
    "pip-cache",
    "pnpm-cache",
    "pnpm-store-prune",
    "poetry-cache",
    "prisma-engines",
    "pyenv-cache",
    "rpm-ostree-clean",
    "rustup-downloads",
    "slack-cache",
    "vscode-cache",
    "zypper-clean",
];
const COSTLY: [&str; 23] = [
    "bazel-cache",
    "bun-cache",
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
    "nix-garbage",
    "pre-commit-cache",
    "pub-cache",
    "puppeteer-browsers",
    "sccache-cache",
    "uv-cache-clean",
    "vcpkg-cache",
    "xcode-derived-data",
    "yarn-berry-cache",
    "yarn-cache",
    "zig-cache",
];
const DATA: [&str; 5] = [
    "maven-repository",
    "playwright-browsers",
    "recycle-bin",
    "snap-old-revisions",
    "trash",
];

#[test]
fn every_rule_has_the_risk_that_was_decided() {
    for (risk, expected) in [
        (Risk::Safe, &SAFE[..]),
        (Risk::Costly, &COSTLY),
        (Risk::Data, &DATA),
    ] {
        let rules = load_book().iterate().filter(|rule| rule.risk == risk);
        let mut found: Vec<&str> = rules.map(|rule| rule.id.as_str()).collect();
        found.sort_unstable();
        assert_eq!(found, expected, "{risk:?}");
    }
}
