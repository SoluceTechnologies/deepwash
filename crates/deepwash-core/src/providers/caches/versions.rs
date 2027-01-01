use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::listing::Problem;
use super::places::Located;
use super::spots::Spot;
use super::survey::Survey;
use crate::platform::{Kind, normalize_for_comparison};
use crate::rules::{Rule, Versions};

const LEADING_LETTER: char = 'v';

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Version(Vec<Number>);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Number {
    length: usize,
    digits: String,
}

impl Version {
    fn read(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        let numbers = name.strip_prefix(LEADING_LETTER).unwrap_or(name).split('.');
        numbers.map(Number::read).collect::<Option<_>>().map(Self)
    }
}

impl Number {
    fn read(text: &str) -> Option<Self> {
        if text.is_empty() || !text.bytes().all(|letter| letter.is_ascii_digit()) {
            return None;
        }
        let digits = text.trim_start_matches('0');
        Some(Self {
            length: digits.len(),
            digits: digits.to_string(),
        })
    }
}

impl Survey<'_> {
    pub fn find_places_in_use(
        &self,
        rule: &Rule,
        versions: &Versions,
    ) -> Result<Vec<PathBuf>, String> {
        let patterns = versions.current.iter();
        let patterns = patterns.filter(|(system, _)| *system == self.system());
        let mut targets = Vec::new();
        for (_, pattern) in patterns {
            let places = rule.places.iter();
            for place in places.filter(|place| place.system == self.system()) {
                for spot in self.list_spots(pattern, place.moved_by.as_ref()) {
                    targets.extend(self.follow_link(&spot)?);
                }
            }
        }
        Ok(targets)
    }

    fn follow_link(&self, spot: &Spot) -> Result<Vec<PathBuf>, String> {
        let link = spot.write_first_place();
        let found = self.describe(&link).map(|found| found.kind);
        if found == Err(Problem::Missing) {
            return Ok(Vec::new());
        }
        let refuse = |problem| match problem {
            Problem::Unreadable(reason) => reason,
            Problem::Missing => "it disappeared".to_string(),
            Problem::NeedsPermission => "macOS hides it".to_string(),
        };
        if found.map_err(refuse)? != Kind::Symlink {
            return Err("it is not a link".to_string());
        }
        let target = self.read_link(&link).map_err(refuse)?;
        let target = spot.folder.join(target);
        let mut places = Vec::new();
        for holder in target.ancestors() {
            match self.resolve(holder) {
                Ok(place) => places.push(normalize_for_comparison(&place)),
                Err(Problem::Missing) => {}
                Err(problem) => return Err(refuse(problem)),
            }
        }
        Ok(places)
    }

    pub fn leave_out_versions_that_stay(
        &self,
        located: Vec<Located>,
        places_in_use: &[PathBuf],
    ) -> Vec<Located> {
        let mut by_folder: BTreeMap<PathBuf, Vec<(Version, Located)>> = BTreeMap::new();
        for place in located {
            let folder = place.path.parent().unwrap_or(&place.path).to_path_buf();
            if let Some(version) = Version::read(&place.path) {
                by_folder.entry(folder).or_default().push((version, place));
            }
        }
        let old = by_folder.into_values().flat_map(|mut versions| {
            let count = versions.len();
            versions.retain(|(_, place)| !self.is_in_use(&place.path, places_in_use));
            let newest_to_keep = if versions.len() < count { 1 } else { 2 };
            versions.sort_by(|(version, place), (other_version, other)| {
                (other_version, &other.path).cmp(&(version, &place.path))
            });
            versions.into_iter().skip(newest_to_keep)
        });
        old.map(|(_, place)| place).collect()
    }

    fn is_in_use(&self, version: &Path, places_in_use: &[PathBuf]) -> bool {
        let programs = self.find_programs();
        let runs = programs.is_some_and(|programs| programs.find_inside(version).is_some());
        let version = normalize_for_comparison(version);
        runs || places_in_use
            .iter()
            .any(|place| place.starts_with(&version))
    }
}

pub fn is_version(path: &Path) -> bool {
    Version::read(path).is_some()
}
