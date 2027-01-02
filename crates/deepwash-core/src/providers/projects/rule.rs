use std::io::Read;
use std::path::Path;

use super::file_names::{FileName, holds_any, holds_each, holds_file};
use super::project_files::is_project;
use super::rule_table::{EXTRA_NAME, RULES};
use crate::exec::REPOSITORY_MARK;
use crate::model::Risk;
use crate::platform::{DirEntryMeta, Kind, metadata, open_ordinary_file};

const CACHE_TAG: &str = "CACHEDIR.TAG";
const CACHE_TAG_SIGNATURE: &[u8; 43] = b"Signature: 8a477f597d28d172789f06886806bc55";

#[derive(Debug)]
pub enum Marker {
    AnyBeside(&'static [FileName]),
    AllBeside(&'static [FileName]),
    FileInside(&'static str),
    ProjectBeside,
    ProjectAround,
    CacheTagInside,
}

#[derive(Debug)]
pub struct Rule {
    pub folders: &'static [&'static str],
    pub kind: &'static str,
    pub marker: Marker,
    pub must_be_ignored: bool,
    pub risk: Risk,
    pub caution: Option<&'static str>,
    pub lock_files: &'static [FileName],
    pub install_records: &'static [&'static str],
    pub made_by_its_tools: &'static [&'static str],
}

pub struct Surroundings<'a> {
    pub folder: &'a Path,
    pub listing: &'a [DirEntryMeta],
    pub is_in_project: bool,
}

impl Surroundings<'_> {
    pub fn find_rule(&self, entry: &DirEntryMeta, extra_names: &[String]) -> Option<&'static Rule> {
        let may_be_a_folder = entry.meta.kind == Kind::Dir || !entry.meta.was_asked();
        if !may_be_a_folder || entry.name == REPOSITORY_MARK {
            return None;
        }
        let is_named = |name: &str| entry.name == name;
        let is_extra = extra_names.iter().any(|name| is_named(name));
        RULES
            .iter()
            .filter(|rule| rule.folders.iter().any(|name| is_named(name)))
            .chain(is_extra.then_some(&EXTRA_NAME))
            .find(|rule| self.has_marker(rule, entry))
    }

    fn has_marker(&self, rule: &Rule, entry: &DirEntryMeta) -> bool {
        match rule.marker {
            Marker::AnyBeside(names) => holds_any(self.listing, names),
            Marker::AllBeside(names) => holds_each(self.listing, names),
            Marker::FileInside(name) => {
                let file = self.folder.join(&entry.name).join(name);
                entry.meta.was_asked()
                    && metadata(&file).is_ok_and(|found| found.kind == Kind::File)
            }
            Marker::ProjectBeside => is_project(self.listing),
            Marker::ProjectAround => self.is_in_project,
            Marker::CacheTagInside => false,
        }
    }
}

pub fn is_tagged_cache(folder: &Path, listing: &[DirEntryMeta]) -> bool {
    holds_file(listing, CACHE_TAG) && has_signature(&folder.join(CACHE_TAG))
}

fn has_signature(tag: &Path) -> bool {
    let mut start = [0; CACHE_TAG_SIGNATURE.len()];
    open_ordinary_file(tag)
        .and_then(|mut file| file.read_exact(&mut start))
        .is_ok_and(|()| start == *CACHE_TAG_SIGNATURE)
}
