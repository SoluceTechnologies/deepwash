use std::path::PathBuf;

use super::advice::Advice;
use super::asking::OF_THIS_COMPUTER;
use super::computer::Computer;
use super::doubt::Doubt;
use super::objection::Objection;
use super::package_files::PackageFiles;
use super::verdict::{Verdict, find_name};
use crate::applications::{Application, Locked, PackageName, Source, leave_out_architecture};
use crate::model::{OwnerCommand, Size, Target};
use crate::safety::find_protected_package;

const UNITS_OF_SNAPS: &str = "etc/systemd/system";
const PARTS_OF_UBUNTU: [&str; 4] = [
    "ubuntu-desktop",
    "ubuntu-desktop-minimal",
    "ubuntu-minimal",
    "ubuntu-standard",
];
const PLACES_OF_SNAPS: [&str; 2] = ["snap", "var/lib/snapd/snap"];

impl Computer<'_> {
    pub fn judge<'a>(&self, application: &'a Application) -> Option<Verdict<'a>> {
        if self.tools.acts_as_root() && !is_held_by_the_system(application.source) {
            return None;
        }
        match self.judge_removal(application) {
            Ok(verdict) => verdict,
            Err(objection) => Verdict::stays(application, objection),
        }
    }

    fn judge_removal<'a>(
        &self,
        application: &'a Application,
    ) -> Result<Option<Verdict<'a>>, Objection> {
        match application.source {
            Source::Bundle => return self.judge_bundle(application),
            Source::Registered | Source::Store => {
                return self.judge_application_of_windows(application);
            }
            _ => {}
        }
        let command = OwnerCommand::find_uninstalling(application.source);
        let Some((command, name)) = command.zip(find_name(application)) else {
            return Ok(None);
        };
        if let Some(locked) = application.locked {
            return Err(explain_lock(locked));
        }
        if application.source == Source::Cask {
            let advice = Advice::about(Source::Cask, name);
            return Err(Objection::InstructionsOfACask(advice));
        }
        let search = self.search;
        if let Some(why) = search.find_what_forbids_the_removal(application, self.gate, self.walker)
        {
            return Err(Objection::Stays(why));
        }
        let offer = self.ask_what_goes(application, command, name)?;
        let going = self.find_what_goes(application.source, &offer.target)?;
        self.look_at_files(application, &going)?;
        if let Some(why) = offer.why_it_cannot_run {
            let goes = offer.what_goes.join(", ");
            return Err(Objection::CannotRun(format!("{why}. It removes {goes}")));
        }
        let sizes = going.iter().map(|one| one.size);
        let verdict = Verdict {
            application,
            name,
            what_goes: offer.what_goes,
            size: sizes
                .reduce(|sum, size| sum + size)
                .unwrap_or(Size::Unknown),
            doubts: self.list_doubts(application, &going, offer.row.needs_administrator),
            target: offer.target,
            services: Vec::new(),
            files_that_stay: Vec::new(),
            objection: None,
        };
        Ok(Some(verdict))
    }

    fn find_what_goes(
        &self,
        source: Source,
        target: &Target,
    ) -> Result<Vec<&Application>, Objection> {
        let names = match source {
            Source::Flatpak { .. } => &target.list_packages_that_go()[..1],
            _ => target.list_packages_that_go(),
        };
        let names = names.iter().map(|name| PackageName {
            source,
            name: name.trim_end_matches(OF_THIS_COMPUTER).to_string(),
        });
        let names: Vec<PackageName> = names.collect();
        if let Some((name, reason)) = find_protected_package(self.system, &names, self.installed) {
            return Err(Objection::TakesWhatMustStay {
                name: name.name.clone(),
                reason,
            });
        }
        let found = names
            .iter()
            .flat_map(|name| self.installed.find_packages(name));
        Ok(found.collect())
    }

    fn look_at_files(
        &self,
        application: &Application,
        going: &[&Application],
    ) -> Result<(), Objection> {
        let files = match application.source {
            Source::Snap => {
                let name = find_name(application).unwrap_or_default();
                let root = self.tools.root();
                let places = PLACES_OF_SNAPS.map(|folder| root.join(folder).join(name));
                PackageFiles::of_a_snap(name, places.into(), &root.join(UNITS_OF_SNAPS))
            }
            Source::Flatpak { .. } => {
                let place = application.place.iter();
                let folders: Vec<PathBuf> = place
                    .filter_map(|place| Some(place.parent()?.to_path_buf()))
                    .collect();
                PackageFiles::in_folders(folders)
            }
            source => {
                let names: Vec<&str> = going.iter().filter_map(|one| find_name(one)).collect();
                let files = (self.list_files)(source, &names).map_err(Objection::Unknown)?;
                PackageFiles::of_packages(files)
            }
        };
        let kept = self.gate.check_that_no_file_is_kept(&files.files);
        kept.map_err(|refusal| Objection::Kept(refusal.to_string()))?;
        let programs = self.programs.ok_or(Objection::ProgramsUnknown)?;
        match files.find_running(programs) {
            Some(program) => Err(match files.find_service_of(&program) {
                Some(unit) => Objection::ServiceIsRunning { program, unit },
                None => Objection::Running(program),
            }),
            None => Ok(()),
        }
    }

    fn list_doubts(
        &self,
        application: &Application,
        going: &[&Application],
        needs_administrator: bool,
    ) -> Vec<Doubt> {
        let listed = self.installed.applications.iter();
        let others = listed.filter(|listed| {
            let goes = going.iter().any(|going| std::ptr::eq(*going, *listed));
            goes && find_name(listed) != find_name(application)
        });
        let others: Vec<String> = others.map(|other| other.name.clone()).collect();
        let others = (!others.is_empty()).then_some(Doubt::TakesApplications(others));
        let parts = going.iter().filter_map(|going| find_name(going));
        let parts: Vec<String> = parts
            .filter(|name| is_a_part_of_ubuntu(name))
            .map(str::to_string)
            .collect();
        let parts = (!parts.is_empty()).then_some(Doubt::TakesPartsOfTheSystem(parts));
        let loses_data = application.source == Source::Snap;
        needs_administrator
            .then_some(Doubt::NeedsAdministrator)
            .into_iter()
            .chain(others)
            .chain(parts)
            .chain(loses_data.then_some(Doubt::LosesItsData))
            .collect()
    }
}

fn is_a_part_of_ubuntu(package: &str) -> bool {
    let name = leave_out_architecture(Source::Apt, package);
    PARTS_OF_UBUNTU.contains(&name)
}

pub(super) fn is_held_by_the_system(source: Source) -> bool {
    match source {
        Source::Apt
        | Source::Dnf
        | Source::Zypper
        | Source::Pacman
        | Source::Snap
        | Source::Flatpak { user: false } => true,
        Source::Flatpak { user: true }
        | Source::AppImage
        | Source::DesktopEntry
        | Source::Bundle
        | Source::Cask
        | Source::Registered
        | Source::Store => false,
    }
}

fn explain_lock(locked: Locked) -> Objection {
    match locked {
        Locked::System(reason) => Objection::PartOfTheSystem(reason),
        Locked::OtherOwner => Objection::Locked("it belongs to another account"),
        Locked::NoUninstaller => {
            Objection::Locked("its package manager does not use the place where it is installed")
        }
    }
}
