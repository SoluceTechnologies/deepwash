use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use super::listing::Problem;
use super::places::{Located, Stays};
use super::survey::Survey;
use crate::platform::{Kind, normalize_for_comparison};
use crate::rules::{Rule, Versions};
use crate::sanitize::escape_text;

const LEADING_LETTER: char = 'v';

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Version(Vec<Number>);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Number {
    length: usize,
    digits: String,
}

impl Version {
    fn read(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        let numbers = name.strip_prefix(LEADING_LETTER).unwrap_or(name).split('.');
        let mut numbers: Vec<Number> = numbers.map(Number::read).collect::<Option<_>>()?;
        while numbers.last().is_some_and(|number| number.length == 0) {
            numbers.pop();
        }
        Some(Self(numbers))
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

#[derive(Debug, Default)]
pub struct InUse {
    pub targets: Vec<PathBuf>,
    on_the_way: Vec<PathBuf>,
}

impl Survey<'_> {
    pub fn find_places_in_use(&self, rule: &Rule, versions: &Versions) -> Result<InUse, String> {
        let patterns = versions.current.iter();
        let patterns = patterns.filter(|(system, _)| *system == self.system());
        let mut in_use = InUse::default();
        for (_, pattern) in patterns {
            let places = rule.places.iter();
            for place in places.filter(|place| place.system == self.system()) {
                let moved_by = place.moved_by.as_ref();
                for link in self.starts().list_places_of_a_link(pattern, moved_by)? {
                    self.follow_link(&link, &mut in_use)?;
                }
            }
        }
        Ok(in_use)
    }

    fn follow_link(&self, link: &Path, in_use: &mut InUse) -> Result<(), String> {
        let found = self.describe(link).map(|found| found.kind);
        if found == Err(Problem::Missing) {
            return Ok(());
        }
        let refuse = |problem| match problem {
            Problem::Unreadable(reason) => reason,
            Problem::Missing => "it disappeared".to_string(),
            Problem::OnARemoteMount(mount) => {
                let mount = escape_text(mount.as_os_str());
                format!(
                    "it is in '{mount}', which is on a network, or given by another program, so it may never answer"
                )
            }
            Problem::NeedsPermission => "macOS hides it".to_string(),
        };
        if found.map_err(refuse)? != Kind::Symlink {
            return Err("it is not a link".to_string());
        }
        let target = self.read_link(link).map_err(refuse)?;
        let target = link.parent().unwrap_or(link).join(target);
        for holder in target.ancestors() {
            match self.resolve(holder) {
                Ok(place) => {
                    if holder == target {
                        in_use.targets.push(place.clone());
                    }
                    in_use.on_the_way.push(normalize_for_comparison(&place));
                }
                Err(Problem::Missing) => {}
                Err(problem) => return Err(refuse(problem)),
            }
        }
        Ok(())
    }

    pub fn mark_versions_that_stay(&self, located: &mut [Located], in_use: &InUse) {
        let mut versions: HashMap<PathBuf, Vec<(Version, bool)>> = HashMap::new();
        for place in located.iter() {
            if let Some(version) = Version::read(&place.path) {
                let is_used = self.is_in_use(&place.path, in_use);
                let beside = versions.entry(find_folder(place)).or_default();
                beside.push((version, is_used));
            }
        }
        let kept: HashMap<PathBuf, BTreeSet<Version>> = versions
            .into_iter()
            .map(|(folder, versions)| (folder, choose_numbers_that_stay(versions)))
            .collect();
        for place in located {
            let kept = kept.get(&find_folder(place));
            match Version::read(&place.path) {
                None => place.keep_what_is_no_version(),
                Some(version) if kept.is_some_and(|kept| kept.contains(&version)) => {
                    place.stays = Some(Stays::ForEveryRule);
                }
                Some(_) => {}
            }
        }
    }

    fn is_in_use(&self, version: &Path, in_use: &InUse) -> bool {
        let programs = self.find_programs();
        let runs = programs.is_some_and(|programs| programs.find_inside(version).is_some());
        let version = normalize_for_comparison(version);
        runs || in_use
            .on_the_way
            .iter()
            .any(|place| place.starts_with(&version))
    }
}

fn find_folder(place: &Located) -> PathBuf {
    let folder = place.path.parent().unwrap_or(&place.path);
    folder.to_path_buf()
}

fn choose_numbers_that_stay(versions: Vec<(Version, bool)>) -> BTreeSet<Version> {
    let (in_use, others): (Vec<_>, Vec<_>) =
        versions.into_iter().partition(|(_, is_in_use)| *is_in_use);
    let mut kept: BTreeSet<Version> = in_use.into_iter().map(|(version, _)| version).collect();
    let newest_to_keep = if kept.is_empty() { 2 } else { 1 };
    let others: BTreeSet<Version> = others
        .into_iter()
        .map(|(version, _)| version)
        .filter(|version| !kept.contains(version))
        .collect();
    kept.extend(others.into_iter().rev().take(newest_to_keep));
    kept
}

pub fn is_version(path: &Path) -> bool {
    Version::read(path).is_some()
}
