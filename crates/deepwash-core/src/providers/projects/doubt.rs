use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::candidate::Candidate;
use super::contents::{Contents, Installation};
use super::git::GitAnswer;
use super::open_project::Activity;
use super::version_control::WorkingCopy;
use crate::model::{Risk, Weight};
use crate::platform::RunningPrograms;
use crate::providers::folder_reasons::{
    DoubtAboutContents, Reason, find_doubt_about_age, find_unreadable_part,
};
use crate::sanitize::escape_text;
use crate::units::has_reached_age;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Doubt {
    #[error("{text}")]
    Caution { text: &'static str, risk: Risk },
    #[error(
        "no lock file is beside it and no install record above names it, so other versions may come back"
    )]
    NoLockFile,
    #[error(
        "the project is not in a Git repository, so nothing confirms that it is build output: it may hold something that exists nowhere else"
    )]
    NoRepository,
    #[error("Git neither tracks nor ignores it, so it may hold work that is saved nowhere")]
    NotIgnored,
    #[error(
        "Git could not say what it tracks there, so it may hold something that exists nowhere else: {0}"
    )]
    GitSilent(String),
    #[error("{0} runs in this project")]
    InUse(String),
    #[error("the running programs could not be listed, so this project may be in use")]
    ProgramsUnknown,
    #[error("a part of it could not be read, so it may hide work that is saved nowhere")]
    PartlyUnreadable,
    #[error("it holds no file, so its age is not known")]
    AgeUnknown,
    #[error("it changed in the last {0} days")]
    Recent(u32),
    #[error("its project{} changed in the last {days} days", name_project(.not_shown.as_deref()))]
    ProjectActive {
        days: u32,
        not_shown: Option<PathBuf>,
    },
    #[error("a part of its project could not be read, so it may have changed lately")]
    ProjectPartlyUnread,
    #[error(
        "'{}' is kept with {}, and Deepwash cannot ask it which files belong to the project, so this may hold the only copy",
        escape_text(.0.folder.as_os_str()),
        .0.system
    )]
    OtherVersionControl(WorkingCopy),
    #[error("it holds a {0} repository, where some work may not be saved elsewhere")]
    RepositoryInside(&'static str),
    #[error("it holds '{}', which the tools for Python environments do not make, so it may exist nowhere else", escape_text(.0))]
    NotMadeByItsTools(OsString),
    #[error("it has no install record, so changes made to its packages cannot be noticed")]
    NoInstallRecord,
    #[error("files changed after the last install, and installing again would not restore them")]
    ChangedSinceInstall,
    #[error("it holds '{}', which the install record does not name, so installing again may not bring it back", escape_text(.0))]
    UnnamedPackage(OsString),
    #[error("it holds '{}', which pnpm set aside because it did not install it, so installing again would not bring it back", escape_text(.0))]
    SetAsideByPnpm(OsString),
}

impl From<DoubtAboutContents> for Doubt {
    fn from(doubt: DoubtAboutContents) -> Self {
        match doubt {
            DoubtAboutContents::PartlyUnreadable => Self::PartlyUnreadable,
            DoubtAboutContents::AgeUnknown => Self::AgeUnknown,
            DoubtAboutContents::Recent(days) => Self::Recent(days),
        }
    }
}

impl Reason for Doubt {
    fn weigh(&self) -> Weight {
        match self {
            Self::NoRepository
            | Self::NotIgnored
            | Self::GitSilent(_)
            | Self::PartlyUnreadable
            | Self::OtherVersionControl(_)
            | Self::RepositoryInside(_)
            | Self::NotMadeByItsTools(_)
            | Self::ChangedSinceInstall
            | Self::UnnamedPackage(_)
            | Self::SetAsideByPnpm(_)
            | Self::Caution {
                risk: Risk::Data, ..
            } => Weight::OnlyCopy,
            Self::Caution { .. } | Self::NoLockFile | Self::NoInstallRecord => Weight::Lasting,
            Self::InUse(_)
            | Self::ProgramsUnknown
            | Self::AgeUnknown
            | Self::Recent(_)
            | Self::ProjectActive { .. }
            | Self::ProjectPartlyUnread => Weight::Passing,
        }
    }
}

impl Doubt {
    pub fn is_about_unsaved_work(&self) -> bool {
        self.weigh() == Weight::OnlyCopy
    }
}

fn name_project(folder: Option<&Path>) -> String {
    folder.map_or_else(String::new, |folder| {
        format!(" '{}'", escape_text(folder.as_os_str()))
    })
}

pub fn list_known_doubts(candidate: &Candidate, answer: &GitAnswer) -> Vec<Doubt> {
    let risk = candidate.rule.risk;
    let caution = candidate.rule.caution;
    let caution = caution.map(|text| Doubt::Caution { text, risk });
    let mut doubts: Vec<Doubt> = caution.into_iter().collect();
    if candidate.lacks_lock_file {
        doubts.push(Doubt::NoLockFile);
    }
    doubts.extend(
        candidate
            .working_copy
            .clone()
            .map(Doubt::OtherVersionControl),
    );
    match answer {
        GitAnswer::NoRepository if candidate.rule.must_be_ignored => {
            doubts.push(Doubt::NoRepository);
        }
        GitAnswer::Unknown(reason) => doubts.push(Doubt::GitSilent(reason.clone())),
        GitAnswer::Known {
            is_ignored: false, ..
        } => doubts.push(Doubt::NotIgnored),
        GitAnswer::NoRepository | GitAnswer::Known { .. } => {}
    }
    doubts
}

pub fn list_doubts_from_use(
    candidate: &Candidate,
    programs: Option<&RunningPrograms>,
) -> Option<Doubt> {
    match programs {
        None => Some(Doubt::ProgramsUnknown),
        Some(programs) => {
            let program = programs.find_inside(&candidate.project)?;
            Some(Doubt::InUse(program.to_string()))
        }
    }
}

pub fn list_doubts_from_project(
    activity: Activity,
    not_shown: Option<&Path>,
    now: SystemTime,
    recent_days: u32,
) -> Option<Doubt> {
    let is_recent = |newest| !has_reached_age(newest, now, recent_days);
    if recent_days == 0 {
        None
    } else if activity.newest.is_some_and(is_recent) {
        Some(Doubt::ProjectActive {
            days: recent_days,
            not_shown: not_shown.map(Path::to_path_buf),
        })
    } else {
        activity
            .has_unread_part
            .then_some(Doubt::ProjectPartlyUnread)
    }
}

pub fn list_doubts_from_contents(
    contents: &Contents,
    now: SystemTime,
    recent_days: u32,
) -> Vec<Doubt> {
    let measured = &contents.measured;
    let from_reading = find_unreadable_part(measured).map(Doubt::from);
    let from_age = find_doubt_about_age(measured, now, recent_days).map(Doubt::from);
    let from_installation = match contents.installation {
        Installation::NoRecord => Some(Doubt::NoInstallRecord),
        Installation::ChangedSince => Some(Doubt::ChangedSinceInstall),
        Installation::NotApplicable | Installation::Untouched => None,
    };
    let from_names = contents.unnamed_package.clone().map(Doubt::UnnamedPackage);
    let set_aside = contents
        .set_aside_by_pnpm
        .clone()
        .map(Doubt::SetAsideByPnpm);
    let not_made = contents
        .not_made_by_its_tools
        .clone()
        .map(Doubt::NotMadeByItsTools);
    from_reading
        .into_iter()
        .chain(from_age)
        .chain(contents.repository_inside.map(Doubt::RepositoryInside))
        .chain(from_installation)
        .chain(from_names)
        .chain(set_aside)
        .chain(not_made)
        .collect()
}
