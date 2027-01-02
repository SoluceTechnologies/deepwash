use std::path::{Path, PathBuf};

use super::moved_folders::is_at_or_below;
use super::spots::{Spot, Step};
use super::survey::Survey;
use crate::rules::RuleBook;

pub struct KnownPlace {
    folder: PathBuf,
    steps: Vec<Step>,
}

impl Survey<'_> {
    pub fn list_known_places(&self, rules: &RuleBook, offered: &[PathBuf]) -> Vec<KnownPlace> {
        let system = self.system();
        let starts = self.starts();
        let mut known: Vec<KnownPlace> = offered.iter().cloned().map(KnownPlace::from).collect();
        for rule in rules.iterate_for(system) {
            let places = rule.places.iter().filter(|place| place.system == system);
            for place in places {
                let spots = starts.list_spots(&place.pattern, place.moved_by.as_ref());
                known.extend(spots.into_iter().map(KnownPlace::from));
            }
            if let Some(row) = rule.find_owner_row(system) {
                let owned = self.with_folders(|folders| folders.list_in_the_home(row));
                known.extend(owned.into_iter().map(KnownPlace::from));
            }
        }
        for place in &mut known {
            if let Ok(real) = self.resolve_folder(&place.folder) {
                place.folder = real;
            }
        }
        known
    }
}

impl KnownPlace {
    pub fn meets(&self, folder: &Path) -> bool {
        let place = self.choose_match_opposite(folder);
        is_at_or_below(&place, folder) || is_at_or_below(folder, &place)
    }

    fn choose_match_opposite(&self, folder: &Path) -> PathBuf {
        let mut place = self.folder.clone();
        for step in &self.steps {
            let name = match step {
                Step::Name(name) => Some(name.as_os_str()),
                Step::AnyName => folder.iter().nth(place.iter().count()),
            };
            let Some(name) = name else {
                return place;
            };
            place.push(name);
        }
        place
    }
}

impl From<Spot> for KnownPlace {
    fn from(spot: Spot) -> Self {
        Self {
            folder: spot.folder,
            steps: spot.steps,
        }
    }
}

impl From<PathBuf> for KnownPlace {
    fn from(folder: PathBuf) -> Self {
        Self {
            folder,
            steps: Vec::new(),
        }
    }
}
