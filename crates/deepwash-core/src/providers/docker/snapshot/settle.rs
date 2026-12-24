use std::iter::once;

use super::facts::InUse;
use super::listed::{Listed, Usable};
use super::look_up::{Clarity, Sightings};
use super::unknowns::UnclearContainers;

pub struct Settled<Object> {
    pub objects: Vec<Object>,
    pub unclear: UnclearContainers,
}

pub fn settle<Object: Usable>(
    listed: Vec<Listed<Object>>,
    counted_by_the_engine: &Sightings,
    not_counted: Option<&Sightings>,
) -> Settled<Object> {
    let sightings = || once(counted_by_the_engine).chain(not_counted);
    let unclear = count_unclear_containers(counted_by_the_engine, not_counted);
    let doubt = if unclear.are_none() {
        InUse::No
    } else {
        InUse::Unknown
    };
    let settle_one = |(index, mut listed): (usize, Listed<Object>)| {
        let has_unlisted_users =
            listed.counted_containers > counted_by_the_engine.count_users(index);
        let unlisted_users = if has_unlisted_users {
            InUse::Yes
        } else {
            InUse::No
        };
        let used_elsewhere = listed.other_users.max(unlisted_users).max(doubt);
        let is_seen = sightings().any(|sightings| sightings.count_users(index) > 0);
        let in_use = if is_seen { InUse::Yes } else { used_elsewhere };
        listed.object.record_use(in_use, used_elsewhere);
        listed.object
    };
    Settled {
        objects: listed.into_iter().enumerate().map(settle_one).collect(),
        unclear,
    }
}

fn count_unclear_containers(one: &Sightings, other: Option<&Sightings>) -> UnclearContainers {
    let mut clarity: Vec<Clarity> = one.list_clarity().collect();
    let others = other.into_iter().flat_map(Sightings::list_clarity);
    for (known, other) in clarity.iter_mut().zip(others) {
        *known = other.max(*known);
    }
    let count = |wanted| clarity.iter().filter(|clarity| **clarity == wanted).count();
    UnclearContainers {
        saying_too_little: count(Clarity::Unclear),
        naming_something_unlisted: count(Clarity::NamesSomethingUnlisted),
    }
}
