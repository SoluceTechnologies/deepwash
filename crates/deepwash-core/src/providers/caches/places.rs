use std::path::{Path, PathBuf};

use super::listing::Problem;
use super::spots::Spot;
use crate::platform::Meta;
use crate::sanitize::escape_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stays {
    ForEveryRule,
    ForItsOwnRule,
}

#[derive(Debug)]
pub struct Located {
    pub path: PathBuf,
    pub root: PathBuf,
    pub meta: Meta,
    pub stays: Option<Stays>,
    pub is_named_by_its_own_path: bool,
    pub moved_outside_by: Option<&'static str>,
}

impl Located {
    pub fn keep_what_is_no_version(&mut self) {
        self.stays.get_or_insert(Stays::ForEveryRule);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, thiserror::Error)]
pub enum Remark {
    #[error(
        "{variable} leads to '{}', which was not searched: '{missing}' is not in it, so nothing shows that it is the folder of {owner}",
        escape_text(.folder.as_os_str())
    )]
    NoProof {
        variable: String,
        folder: PathBuf,
        missing: String,
        owner: String,
    },
    #[error(
        "{variable} leads to '{}', which may belong to you or to another use, so no cache was looked for there",
        escape_text(.folder.as_os_str())
    )]
    StrangeVariable {
        variable: &'static str,
        folder: PathBuf,
    },
    #[error(
        "no cache was looked for in '{}': it is on a network, or given by another program, so it may never answer",
        escape_text(.0.as_os_str())
    )]
    RemoteMount(PathBuf),
    #[error(
        "'{}' is a link, so it is not offered: removing a link frees nothing",
        escape_text(.0.as_os_str())
    )]
    Link(PathBuf),
    #[error(
        "'{}' is not offered, because its removal would touch your home folder or a folder of Deepwash",
        escape_text(.0.as_os_str())
    )]
    AroundWhatMustStay(PathBuf),
}

#[derive(Debug, Default)]
pub struct Places {
    pub located: Vec<Located>,
    pub hidden: Vec<PathBuf>,
    pub unreadable: Vec<(PathBuf, String)>,
    pub remarks: Vec<Remark>,
}

impl Places {
    pub fn note_unreachable_spot(&mut self, spot: &Spot, problem: Problem) {
        match problem {
            Problem::NeedsPermission => self.hidden.push(spot.write_first_place()),
            other => self.note_problem(&spot.folder, other),
        }
    }

    pub fn note_problem(&mut self, path: &Path, problem: Problem) {
        match problem {
            Problem::Missing => {}
            Problem::NeedsPermission => self.hidden.push(path.to_path_buf()),
            Problem::OnARemoteMount(mount) => self.remarks.push(Remark::RemoteMount(mount)),
            Problem::Unreadable(reason) => self.unreadable.push((path.to_path_buf(), reason)),
        }
    }
}
