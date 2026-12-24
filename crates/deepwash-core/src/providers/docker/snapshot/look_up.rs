use std::collections::BTreeSet;

use super::uses::Uses;
use crate::exec::EngineError;
use crate::model::CancelToken;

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

pub fn look_up<'uses>(
    containers: impl Iterator<Item = &'uses Uses>,
    listed_objects: usize,
    find_objects: impl Fn(&str) -> Vec<usize>,
    may_name_nothing: impl Fn(&str) -> bool,
    cancel: &CancelToken,
) -> Result<Sightings, EngineError> {
    let mut sightings = Sightings {
        objects_of_containers: Vec::new(),
        users_of_objects: vec![0; listed_objects],
        unclear_containers: Vec::new(),
    };
    for uses in containers {
        stop_if_cancelled(cancel)?;
        let mut named = BTreeSet::new();
        let mut is_unclear = !uses.are_all_known();
        for spellings in uses.list_known() {
            let found = spellings.iter().flat_map(|written| find_objects(written));
            let found: Vec<usize> = found.collect();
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
    Ok(sightings)
}

pub fn stop_if_cancelled(cancel: &CancelToken) -> Result<(), EngineError> {
    if cancel.is_cancelled() {
        Err(EngineError::Cancelled)
    } else {
        Ok(())
    }
}
