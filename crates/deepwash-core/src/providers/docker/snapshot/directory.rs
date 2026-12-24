use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::ops::Bound;

pub struct Directory<Name> {
    objects: BTreeMap<Name, Vec<usize>>,
}

impl<Name: Borrow<str> + Ord> Directory<Name> {
    pub fn read(names: impl IntoIterator<Item = Option<Name>>) -> Self {
        let mut objects: BTreeMap<Name, Vec<usize>> = BTreeMap::new();
        for (object, name) in names.into_iter().enumerate() {
            if let Some(name) = name {
                objects.entry(name).or_default().push(object);
            }
        }
        Self { objects }
    }

    pub fn find(&self, name: &str) -> impl Iterator<Item = usize> {
        self.objects.get(name).into_iter().flatten().copied()
    }

    pub fn find_beginning_with(&self, beginning: &str) -> impl Iterator<Item = usize> {
        let from = (Bound::Included(beginning), Bound::Unbounded);
        let names = self.objects.range::<str, _>(from);
        let names = names.take_while(move |(name, _)| (*name).borrow().starts_with(beginning));
        names.flat_map(|(_, objects)| objects).copied()
    }
}
