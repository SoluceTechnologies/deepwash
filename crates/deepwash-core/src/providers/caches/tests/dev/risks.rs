use super::find_alone;
use crate::model::Risk;
use crate::safety::System;

const SAFE: [&str; 9] = [
    ".cache/ccache/0",
    ".cache/go-build",
    ".cargo/registry/cache",
    ".rustup/downloads",
    "go/pkg/mod",
    ".cache/node-gyp",
    ".cache/pip",
    ".cache/pypoetry/artifacts",
    ".npm/_cacache",
];
const COSTLY: [&str; 8] = [
    ".cache/bazel",
    ".cache/vcpkg/archives",
    ".bun/install/cache",
    ".cache/Cypress",
    ".cache/electron",
    ".cache/puppeteer",
    ".cache/yarn/v6",
    ".yarn/berry/cache",
];
const DATA: [&str; 2] = [".cache/ms-playwright", ".cache/pre-commit"];

#[test]
fn what_a_checksum_brings_back_is_ticked() {
    for cache in SAFE {
        let item = find_alone(System::Linux, cache);
        assert_eq!(item.risk, Risk::Safe, "{cache}");
        assert!(item.preselected, "{cache}");
    }
}

#[test]
fn what_projects_run_from_and_large_downloads_are_costly() {
    for cache in COSTLY {
        let item = find_alone(System::Linux, cache);
        assert_eq!(item.risk, Risk::Costly, "{cache}");
        assert!(!item.preselected, "{cache}");
    }
}

#[test]
fn a_folder_that_may_hold_the_work_or_a_login_of_a_person_is_data() {
    for cache in DATA {
        let item = find_alone(System::Linux, cache);
        assert_eq!(item.risk, Risk::Data, "{cache}");
        assert!(!item.preselected, "{cache}");
    }
}
