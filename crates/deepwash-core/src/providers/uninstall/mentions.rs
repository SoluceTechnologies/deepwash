use super::findings::Findings;
use super::places::{FOLDERS_BY_NAME, GROUP_CONTAINERS, HOME, WrittenPlace, is_one_plain_name};
use super::{LeftAlone, Search};
use crate::applications::Application;

const TIED_BY_ITS_NAME: &str = "only its name says that it belongs to this application";
const PERHAPS_SHARED: &str =
    "several applications may share it, and only their signatures tell which ones";

impl Search<'_> {
    pub(super) fn mention_folder_by_name(
        &self,
        application: &Application,
        findings: &mut Findings,
    ) {
        let name = application.name_in_information.as_deref();
        let Some(name) = name.filter(|name| is_one_plain_name(name)) else {
            return;
        };
        let written = WrittenPlace {
            start: HOME,
            folders: FOLDERS_BY_NAME.map(str::to_string).into(),
            name: name.into(),
        };
        match self.locate(&written) {
            Ok(Some(entry)) => findings.mention(LeftAlone::new(&entry.path, TIED_BY_ITS_NAME)),
            Ok(None) => {}
            Err(problem) => findings.mention(problem),
        }
    }

    pub(super) fn mention_group_containers(&self, identifier: &str, findings: &mut Findings) {
        let folder = self
            .disk
            .enter(&self.home, &GROUP_CONTAINERS.map(str::to_string));
        let listing = folder.and_then(|folder| {
            let listed = folder.map(|folder| Ok((self.disk.list(&folder)?, folder)));
            listed.transpose()
        });
        match listing {
            Ok(Some((names, folder))) => {
                let names = names.iter().filter_map(|name| name.to_str());
                for name in names.filter(|name| ends_with_identifier(name, identifier)) {
                    findings.mention(LeftAlone::new(&folder.join(name), PERHAPS_SHARED));
                }
            }
            Ok(None) => {}
            Err(problem) => findings.mention(problem),
        }
    }
}

fn ends_with_identifier(name: &str, identifier: &str) -> bool {
    let start = name.len().checked_sub(identifier.len());
    start.is_some_and(|start| {
        let is_whole_part = start == 0 || name.as_bytes()[start - 1] == b'.';
        is_whole_part && name.as_bytes()[start..].eq_ignore_ascii_case(identifier.as_bytes())
    })
}
