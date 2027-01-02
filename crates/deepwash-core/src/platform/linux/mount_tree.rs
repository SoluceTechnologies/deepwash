use std::collections::HashMap;
use std::path::Path;

pub struct MountPoint<'table> {
    pub identifier: &'table [u8],
    pub parent: &'table [u8],
    pub place: &'table Path,
}

pub struct MountTree<'table> {
    points: HashMap<&'table [u8], MountPoint<'table>>,
}

impl<'table> MountTree<'table> {
    pub fn new(points: impl Iterator<Item = MountPoint<'table>>) -> Self {
        Self {
            points: points.map(|point| (point.identifier, point)).collect(),
        }
    }

    pub fn is_visible(&self, identifier: &[u8]) -> bool {
        let Some(mut point) = self.points.get(identifier) else {
            return false;
        };
        if self.is_covered(point) {
            return false;
        }
        for _ in 0..self.points.len() {
            if self.is_below_another(point) {
                return false;
            }
            let parent = self.points.get(point.parent);
            let Some(parent) = parent.filter(|parent| parent.identifier != point.identifier) else {
                return true;
            };
            let is_over_its_parent = point.place == parent.place;
            if !is_over_its_parent && self.is_covered(parent) {
                return false;
            }
            point = parent;
        }
        true
    }

    fn is_covered(&self, point: &MountPoint) -> bool {
        self.list_others(point)
            .any(|other| other.parent == point.identifier && other.place == point.place)
    }

    fn is_below_another(&self, point: &MountPoint) -> bool {
        self.list_others(point).any(|other| {
            other.identifier != point.parent
                && other.parent == point.parent
                && other.place != point.place
                && point.place.starts_with(other.place)
        })
    }

    fn list_others(&self, point: &MountPoint) -> impl Iterator<Item = &MountPoint<'table>> {
        let others = self.points.values();
        others.filter(move |other| other.identifier != point.identifier)
    }
}
