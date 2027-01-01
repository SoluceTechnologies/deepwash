use super::{Component, PathPattern};
use crate::safety::System;

impl PathPattern {
    pub(super) fn can_reach_the_same_folder(&self, other: &Self, system: System) -> bool {
        let mut pairs = self.components().iter().zip(other.components());
        self.start() == other.start()
            && pairs.all(|pair| match pair {
                (Component::Name(name), Component::Name(other)) => is_same(system, name, other),
                _ => true,
            })
            && !self.is_a_fixed_folder_beside_a_wildcard_of(other)
            && !other.is_a_fixed_folder_beside_a_wildcard_of(self)
    }

    fn is_a_fixed_folder_beside_a_wildcard_of(&self, longer: &Self) -> bool {
        let names_before_a_wildcard = longer.list_fixed_components().len();
        let length = self.components().len();
        self.list_fixed_components().len() == length
            && names_before_a_wildcard < length
            && length < longer.components().len()
    }

    pub(super) fn is_same_path(&self, other: &Self, system: System) -> bool {
        let mut pairs = self.components().iter().zip(other.components());
        self.start() == other.start()
            && self.components().len() == other.components().len()
            && pairs.all(|pair| match pair {
                (Component::Name(name), Component::Name(other)) => is_same(system, name, other),
                (Component::Wildcard, Component::Wildcard) => true,
                _ => false,
            })
    }
}

pub(super) fn is_same(system: System, name: &str, other: &str) -> bool {
    name == other || (system != System::Linux && name.eq_ignore_ascii_case(other))
}
