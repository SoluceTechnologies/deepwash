use std::collections::BTreeSet;

use super::listed::Listed;
use super::uses::{Spellings, Uses};

pub struct Sightings {
    objects_of_containers: Vec<BTreeSet<usize>>,
    users_of_objects: Vec<u64>,
    unclear_containers: Vec<bool>,
}

impl Sightings {
    pub fn list_objects(&self, container: usize) -> impl Iterator<Item = usize> {
        self.objects_of_containers[container].iter().copied()
    }

    pub fn count_users(&self, object: usize) -> u64 {
        self.users_of_objects[object]
    }

    pub fn list_unclear_containers(&self) -> impl Iterator<Item = usize> {
        let containers = self.unclear_containers.iter().enumerate();
        containers.filter_map(|(container, is_unclear)| is_unclear.then_some(container))
    }
}

pub fn look_up<'uses, Object>(
    containers: impl Iterator<Item = &'uses Uses>,
    objects: &[Listed<Object>],
    is_named: impl Fn(&Object, &str) -> bool,
    may_name_nothing: impl Fn(&str) -> bool,
) -> Sightings {
    let mut sightings = Sightings {
        objects_of_containers: Vec::new(),
        users_of_objects: vec![0; objects.len()],
        unclear_containers: Vec::new(),
    };
    let find_named = |spellings: &Spellings| -> Vec<usize> {
        let is_found = |object: &Object| spellings.iter().any(|written| is_named(object, written));
        let objects = objects.iter().enumerate();
        let found = objects.filter(|(_, listed)| is_found(&listed.object));
        found.map(|(index, _)| index).collect()
    };
    for uses in containers {
        let mut named = BTreeSet::new();
        let mut is_unclear = !uses.are_all_known();
        for spellings in uses.list_known() {
            let found = find_named(spellings);
            let may_be_missing = spellings.iter().all(|written| may_name_nothing(written));
            is_unclear |= found.is_empty() && !may_be_missing;
            named.extend(found);
        }
        for object in &named {
            sightings.users_of_objects[*object] += 1;
        }
        sightings.objects_of_containers.push(named);
        sightings.unclear_containers.push(is_unclear);
    }
    sightings
}
