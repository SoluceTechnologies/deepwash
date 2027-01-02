use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::application_item::name_source;
use super::computer::Computer;
use super::doubt::Doubt;
use super::objection::Objection;
use super::services::Service;
use super::verdict::{Verdict, find_name};
use crate::applications::{Application, Locked, find_main_program};
use crate::exec::read_other_programs;
use crate::model::{FileIdentity, Method, Size, Target};
use crate::platform::{RunningPrograms, metadata, normalize_for_comparison};
use crate::sanitize::clean_text;

const PARTS_OUTSIDE: [&str; 3] = [
    "Contents/Library/SystemExtensions",
    "Contents/Library/LaunchDaemons",
    "Contents/Library/LaunchServices",
];
const LONGEST_END_OF_A_SERVICE: Duration = Duration::from_secs(5);
const PAUSE_BETWEEN_LOOKS: Duration = Duration::from_millis(100);

impl Computer<'_> {
    pub(super) fn judge_bundle<'a>(
        &self,
        application: &'a Application,
    ) -> Result<Option<Verdict<'a>>, Objection> {
        match application.locked {
            Some(Locked::System(reason)) => return Err(Objection::Locked(reason.to_string())),
            Some(_) => return Err(Objection::BundleOfAnotherAccount),
            None => {}
        }
        let place = application.place.as_deref();
        let place = place.ok_or(Objection::NotInstalled)?;
        let found = metadata(place).map_err(|_| Objection::NotInstalled)?;
        let search = self.search;
        let forbidden = search.find_what_forbids_the_removal(application, self.gate, self.walker);
        if let Some(why) = forbidden {
            return Err(Objection::Stays(why));
        }
        let outside = PARTS_OUTSIDE.iter().find(|part| {
            let part = part.split('/');
            let part = part.fold(place.to_path_buf(), |folder, name| folder.join(name));
            part.symlink_metadata().is_ok()
        });
        if let Some(part) = outside {
            return Err(Objection::WorksOutside(part));
        }
        let services = self.find_services_to_stop(application, name_source(application.source));
        let programs = self.programs.ok_or(Objection::ProgramsUnknown)?;
        let running = self.find_running_in(place, programs, &services);
        if let Some(program) = running {
            return Err(Objection::BundleIsRunning(program));
        }
        let Some(name) = find_name(application) else {
            return Ok(None);
        };
        Ok(Some(Verdict {
            application,
            name,
            target: describe_bundle(place, found.identity),
            what_goes: vec![format!("{}, to the Trash", clean_text(place.as_os_str()))],
            size: Size::Unknown,
            doubts: vec![Doubt::OnlyWhenChosen],
            services,
            files_that_stay: self.list_files_that_start_it(place),
            objection: None,
        }))
    }

    fn find_running_in(
        &self,
        bundle: &Path,
        programs: &RunningPrograms,
        services: &[Service],
    ) -> Option<String> {
        let local = &self.search.disk.local;
        let main_program = find_main_program(local, bundle);
        let main_program = main_program.as_deref().map(normalize_for_comparison);
        let list_spellings = |service: &Service| {
            let real = local.resolve(&service.program).ok();
            let spellings = real.iter().chain([&service.program]);
            let spellings = spellings.map(|program| normalize_for_comparison(program));
            spellings.collect::<Vec<_>>()
        };
        let stopped = main_program.iter().flat_map(|main| {
            let others = services.iter().map(list_spellings);
            others.filter(|spellings| !spellings.contains(main))
        });
        let stopped: HashSet<PathBuf> = stopped.flatten().collect();
        let bundle = normalize_for_comparison(bundle);
        let is_started = |file: &Path| file.starts_with(&bundle) && !stopped.contains(file);
        programs.find_started_from(is_started).map(str::to_string)
    }

    pub(super) fn wait_until_nothing_runs_in(&self, bundle: &Path) -> Result<(), Objection> {
        let beginning = Instant::now();
        loop {
            let programs = read_other_programs().ok_or(Objection::ProgramsUnknown)?;
            let Some(program) = self.find_running_in(bundle, &programs, &[]) else {
                return Ok(());
            };
            if beginning.elapsed() >= LONGEST_END_OF_A_SERVICE {
                return Err(Objection::ServiceStillRuns(program));
            }
            thread::sleep(PAUSE_BETWEEN_LOOKS);
        }
    }
}

pub(super) fn describe_bundle(place: &Path, identity: FileIdentity) -> Target {
    Target::Path {
        path: place.to_path_buf(),
        root: place.parent().unwrap_or(place).to_path_buf(),
        identity,
        method: Method::Trash,
    }
}
