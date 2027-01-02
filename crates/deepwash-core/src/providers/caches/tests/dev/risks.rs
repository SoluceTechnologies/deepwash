use super::find_alone;
use crate::model::Risk;
use crate::safety::System;

const SAFE: [&str; 2] = [".cache/node-gyp", ".npm/_cacache"];
const COSTLY: [&str; 6] = [
    ".bun/install/cache",
    ".cache/Cypress",
    ".cache/electron",
    ".cache/puppeteer",
    ".cache/yarn/v6",
    ".yarn/berry/cache",
];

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
