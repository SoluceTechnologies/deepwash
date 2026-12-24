use std::collections::BTreeSet;

use super::facts::keep_filled;

pub type Spellings = Vec<String>;

#[derive(Debug, Default)]
pub struct Uses {
    known: BTreeSet<Spellings>,
    is_answered: bool,
    is_doubtful: bool,
}

impl Uses {
    pub fn answer(&mut self) {
        self.is_answered = true;
    }

    pub fn doubt(&mut self) {
        self.is_doubtful = true;
    }

    pub fn add(&mut self, spellings: impl IntoIterator<Item = Option<String>>) {
        let spellings = spellings.into_iter().filter_map(keep_filled);
        let spellings: Spellings = spellings.collect();
        if spellings.is_empty() {
            self.doubt();
        } else {
            self.known.insert(spellings);
        }
    }

    pub fn unite(&mut self, other: Self) {
        self.known.extend(other.known);
        self.is_answered |= other.is_answered;
        self.is_doubtful |= other.is_doubtful;
    }

    pub fn list_known(&self) -> impl Iterator<Item = &Spellings> {
        self.known.iter()
    }

    pub fn are_all_known(&self) -> bool {
        self.is_answered && !self.is_doubtful
    }
}

#[derive(Debug, Default)]
pub struct ContainerUses {
    pub own_image: Uses,
    pub mounted_images: Uses,
    pub volumes: Uses,
    pub folders: Uses,
    pub networks: Uses,
}

impl ContainerUses {
    pub fn unite(&mut self, other: Self) {
        let Self {
            own_image,
            mounted_images,
            volumes,
            folders,
            networks,
        } = other;
        self.own_image.unite(own_image);
        self.mounted_images.unite(mounted_images);
        self.volumes.unite(volumes);
        self.folders.unite(folders);
        self.networks.unite(networks);
    }
}
