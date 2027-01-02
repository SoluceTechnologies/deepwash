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
            return Err(explain_lock(locked));
        }
        let target = (self.offer_through_windows)(application);
        let target = target.map_err(Objection::NoUninstaller)?;
        let folders = [application.place.clone(), find_folder(&target)];
        let folders: Vec<PathBuf> = folders.into_iter().flatten().collect();
        self.check_folders(application, &folders)?;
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
            doubts: vec![find_doubt(&target)],
            target,
            services: Vec::new(),
            files_that_stay: Vec::new(),
            objection: None,
        }))
    }
}

impl Computer<'_> {
    fn check_folders(
        &self,
        application: &Application,
        folders: &[PathBuf],
    ) -> Result<(), Objection> {
        let places = folders.iter().map(Some);
        let places = places.chain(folders.is_empty().then_some(None));
        for place in places {
            let located = Application {
                place: place.cloned(),
                ..application.clone()
            };
            let (search, gate) = (self.search, self.gate);
            if let Some(why) = search.find_what_forbids_the_removal(&located, gate, self.walker) {
                return Err(Objection::Stays(why));
            }
        }
        let programs = self.programs.ok_or(Objection::ProgramsUnknown)?;
        let files = PackageFiles::in_folders(folders.to_vec());
        files
            .find_running(programs)
            .map_or(Ok(()), |program| Err(Objection::Running(program)))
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

fn explain_lock(locked: Locked) -> Objection {
    match locked {
        Locked::System(reason) => Objection::PartOfTheSystem(reason),
        Locked::OtherOwner => Objection::Locked(ANOTHER_ACCOUNT),
        Locked::NoUninstaller => Objection::Locked(NO_UNINSTALLER),
    }
}
