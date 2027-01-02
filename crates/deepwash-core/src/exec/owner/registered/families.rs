use std::collections::HashSet;

use crate::platform::StorePackage;
use crate::sanitize::clean_text;

#[derive(Debug, PartialEq, Eq)]
pub(in crate::exec::owner) struct WhatWent {
    pub is_still_there: bool,
    pub others: Vec<String>,
}

pub(in crate::exec::owner) fn compare_families(
    before: &[StorePackage],
    after: &[StorePackage],
    removed: &str,
) -> WhatWent {
    let left: HashSet<&str> = after.iter().map(|one| one.family.as_str()).collect();
    let removed = before.iter().find(|one| one.full_name == removed);
    let family = removed.map_or("", |one| one.family.as_str());
    let applications = before.iter().filter(|one| one.is_an_application);
    let gone = applications.filter(|one| !left.contains(one.family.as_str()));
    let others = gone.filter(|one| one.family != family);
    WhatWent {
        is_still_there: left.contains(family),
        others: others.map(|one| clean_text(one.family.as_ref())).collect(),
    }
}
