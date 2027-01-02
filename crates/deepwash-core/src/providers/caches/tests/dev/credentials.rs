use super::{Folder, SYSTEMS, check_that_only_the_caches_go};
use crate::safety::System;

const ON_EVERY_SYSTEM: [Folder; 1] = [Folder {
    caches: &[".bun/install/cache"],
    stays: &[".bunfig.toml", ".npmrc", ".yarnrc", ".yarnrc.yml"],
}];
const ON_LINUX: [Folder; 1] = [Folder {
    caches: &[".npm/_cacache"],
    stays: &[".npm/_logs/log", ".npmrc"],
}];

#[test]
fn credentials_beside_a_cache_stay() {
    for system in SYSTEMS {
        for folder in &ON_EVERY_SYSTEM {
            check_that_only_the_caches_go(system, folder);
        }
    }
    for folder in &ON_LINUX {
        check_that_only_the_caches_go(System::Linux, folder);
    }
}
