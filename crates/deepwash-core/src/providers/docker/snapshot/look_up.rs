use std::collections::BTreeSet;

use super::uses::Uses;
use crate::exec::EngineError;
use crate::model::CancelToken;

pub struct Sightings {
    objects_of_containers: Vec<BTreeSet<usize>>,
    users_of_objects: Vec<u64>,
    clarity_of_containers: Vec<Clarity>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clarity {
    Clear,
    NamesSomethingUnlisted,
    Unclear,
}

impl Sightings {
    pub fn list_objects(&self, container: usize) -> impl Iterator<Item = usize> {
        self.objects_of_containers[container].iter().copied()
    }

    pub fn count_users(&self, object: usize) -> u64 {
        self.users_of_objects[object]
    }

    pub fn list_clarity(&self) -> impl Iterator<Item = Clarity> {
        self.clarity_of_containers.iter().copied()
    }
}

pub fn look_up<'uses>(
    containers: impl Iterator<Item = &'uses Uses>,
    listed_objects: usize,
    find_objects: impl Fn(&str) -> Vec<usize>,
    explain_no_object: impl Fn(&str) -> Clarity,
    cancel: &CancelToken,
) -> Result<Sightings, EngineError> {
    let mut sightings = Sightings {
        objects_of_containers: Vec::new(),
        users_of_objects: vec![0; listed_objects],
        clarity_of_containers: Vec::new(),
    };
    for uses in containers {
        stop_if_cancelled(cancel)?;
        let mut named = BTreeSet::new();
        let mut clarity = if uses.are_all_known() {
            Clarity::Clear
        } else {
            Clarity::Unclear
        };
        for spellings in uses.list_known() {
            let found = spellings.iter().flat_map(|written| find_objects(written));
            let found: Vec<usize> = found.collect();
            if found.is_empty() {
                let reasons = spellings.iter().map(|written| explain_no_object(written));
                clarity = reasons.fold(clarity, Clarity::max);
            }
            named.extend(found);
        }
        for object in &named {
            sightings.users_of_objects[*object] += 1;
        }
        sightings.objects_of_containers.push(named);
        sightings.clarity_of_containers.push(clarity);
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
