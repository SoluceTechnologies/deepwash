use std::path::PathBuf;

use super::computer::Computer;
use super::doubt::Doubt;
use super::objection::Objection;
use super::package_files::PackageFiles;
use super::verdict::{Verdict, find_name};
use crate::applications::{Application, Locked, Source};
use crate::model::{OwnerCommand, Size, Target};
use crate::platform::find_windows_folder;

const SEPARATOR: char = '\\';
const NO_UNINSTALLER: &str = "Windows knows no uninstaller for it";
const ANOTHER_ACCOUNT: &str = "it belongs to another account";

impl Computer<'_> {
    pub(super) fn judge_application_of_windows<'a>(
        &self,
        application: &'a Application,
    ) -> Result<Option<Verdict<'a>>, Objection> {
        let Some(name) = find_name(application) else {
            return Ok(None);
        };
        if let Some(locked) = application.locked {
            return Err(Objection::Locked(explain_lock(locked).into()));
        }
        let target = (self.offer_through_windows)(application);
        let target = target.map_err(Objection::NoUninstaller)?;
        let located = Application {
            place: application.place.clone().or_else(|| find_folder(&target)),
            ..application.clone()
        };
        let search = self.search;
        let forbidden = search.find_what_forbids_the_removal(&located, self.gate, self.walker);
        if let Some(why) = forbidden {
            return Err(Objection::Stays(why));
        }
        let programs = self.programs.ok_or(Objection::ProgramsUnknown)?;
        let files = PackageFiles::in_folders(located.place.into_iter().collect());
        if let Some(program) = files.find_running(programs) {
            return Err(Objection::Running(program));
        }
        let version = application.version.as_deref().unwrap_or_default();
        let what_goes = format!("{} {version}", application.name);
        Ok(Some(Verdict {
            application,
            name,
            what_goes: vec![what_goes.trim_end().to_string()],
            size: match application.source {
                Source::Registered => application.size,
                _ => Size::Unknown,
            },
            doubts: vec![Doubt::OnlyWhenChosen, find_doubt(&target)],
            target,
            services: Vec::new(),
            objection: None,
        }))
    }
}

fn find_doubt(target: &Target) -> Doubt {
    match target {
        Target::Owner {
            command: OwnerCommand::StoreRemove,
            ..
        } => Doubt::LosesItsDataForGood,
        _ => Doubt::UnknownToDeepwash,
    }
}

fn find_folder(target: &Target) -> Option<PathBuf> {
    let Target::Owner {
        command: OwnerCommand::RegisteredUninstaller,
        command_line,
        ..
    } = target
    else {
        return None;
    };
    let (folder, _) = command_line.first()?.rsplit_once(SEPARATOR)?;
    let folder = PathBuf::from(folder);
    let is_of_windows = find_windows_folder().is_some_and(|windows| folder.starts_with(windows));
    (!is_of_windows).then_some(folder)
}

fn explain_lock(locked: Locked) -> &'static str {
    match locked {
        Locked::System(reason) => reason,
        Locked::OtherOwner => ANOTHER_ACCOUNT,
        Locked::NoUninstaller => NO_UNINSTALLER,
    }
}
