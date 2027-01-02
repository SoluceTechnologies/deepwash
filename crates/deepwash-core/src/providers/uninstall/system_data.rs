use std::path::{Path, PathBuf};

use super::findings::Findings;
use super::font_caches::FontCaches;
use super::looking::find_caution;
use super::places::{Place, WrittenPlace};
use super::shared::Claim;
use super::{LeftAlone, Leftover, Search};
use crate::applications::NotLocal;
use crate::platform::Kind;
use crate::sanitize::clean_text;

const COMMON: &str = "common";
const CURRENT: &str = "current";
const NOT_A_FOLDER: &str = "it is not a folder";
const LEADS_ELSEWHERE: &str = "its folder 'current' leads out of it";

impl Search<'_> {
    pub(super) fn look_at_system_data(
        &self,
        place: &Place,
        written: &WrittenPlace,
        claim: &Claim,
        findings: &mut Findings,
    ) {
        let (path, obstacle) = match self.find_system_data(written) {
            Ok(None) => return,
            Ok(Some(found)) => found,
            Err(problem) => {
                return findings.refuse(problem.of_a_place_not_seen(place.goes));
            }
        };
        let must_stay = obstacle.is_some();
        let objection = claim.find_objection(place.kind).map(str::to_string);
        match obstacle.or(objection) {
            Some(why) => findings.refuse(LeftAlone {
                goes: place.goes,
                must_stay,
                is_outside_the_home: true,
                ..LeftAlone::new(&path, why)
            }),
            None => findings.offer(Leftover {
                path,
                kind: place.kind,
                tie: place.tie,
                goes: place.goes,
                caution: find_caution(place),
                agent: None,
                is_outside_the_home: true,
            }),
        }
    }

    fn find_system_data(
        &self,
        written: &WrittenPlace,
    ) -> Result<Option<(PathBuf, Option<String>)>, LeftAlone> {
        let names = written.folders.iter().map(PathBuf::from);
        let holder: PathBuf = std::iter::once(self.root.clone()).chain(names).collect();
        let holder = match self.disk.local.resolve(&holder) {
            Ok(holder) => holder,
            Err(NotLocal::Missing) => return Ok(None),
            Err(problem) => return Err(LeftAlone::new(&holder, format!("it {problem}"))),
        };
        let Some(entry) = self.disk.find(&holder, &written.name)? else {
            return Ok(None);
        };
        if entry.kind != Kind::Dir {
            return Ok(Some((entry.path, Some(NOT_A_FOLDER.into()))));
        }
        let obstacle = self.find_what_stands_in(&entry.path)?;
        Ok(Some((entry.path, obstacle)))
    }

    fn find_what_stands_in(&self, folder: &Path) -> Result<Option<String>, LeftAlone> {
        self.disk.list(folder)?;
        let current = folder.join(CURRENT);
        let common = folder.join(COMMON);
        let searched = match self.disk.local.resolve(&current) {
            Ok(revision) if revision.starts_with(folder) => vec![common.clone(), revision],
            Ok(_) => return Ok(Some(LEADS_ELSEWHERE.into())),
            Err(NotLocal::Missing | NotLocal::LeadsNowhere(_)) => vec![folder.to_path_buf()],
            Err(problem) => return Err(LeftAlone::new(&current, format!("it {problem}"))),
        };
        let fonts = FontCaches::in_common_data(&common, &self.disk.local);
        let says_nothing = |file: &Path| file == current || fonts.hold(file);
        for inside in searched {
            if let Some(file) = self.disk.find_file_below(&inside, says_nothing)? {
                let shown = clean_text(file.strip_prefix(folder).unwrap_or(&file).as_os_str());
                return Ok(Some(format!(
                    "it holds files, such as '{shown}'. Containers, virtual machines and the data of servers may stand there"
                )));
            }
        }
        Ok(None)
    }
}
