use std::path::Path;

use super::application_item::name_source;
use super::computer::Computer;
use super::doubt::Doubt;
use super::objection::Objection;
use super::services::Service;
use super::verdict::{Verdict, find_name};
use crate::applications::{Application, Locked};
use crate::model::{FileIdentity, Method, Size, Target};
use crate::platform::{metadata, normalize_for_comparison};
use crate::sanitize::clean_text;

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
        let services = self.find_services_to_stop(application, name_source(application.source));
        self.check_nothing_runs_in(place, &services)?;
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
            objection: None,
        }))
    }

    fn check_nothing_runs_in(&self, bundle: &Path, services: &[Service]) -> Result<(), Objection> {
        let programs = self.programs.ok_or(Objection::ProgramsUnknown)?;
        let bundle = normalize_for_comparison(bundle);
        let stopped = services.iter();
        let stopped: Vec<_> = stopped
            .map(|service| normalize_for_comparison(&service.program))
            .collect();
        let is_open = |file: &Path| {
            file.starts_with(&bundle) && !stopped.iter().any(|program| program == file)
        };
        match programs.find_started_from(is_open) {
            Some(program) => Err(Objection::Running(program)),
            None => Ok(()),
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
