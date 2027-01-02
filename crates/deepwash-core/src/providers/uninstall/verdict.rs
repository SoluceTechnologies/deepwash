use super::bundles::describe_bundle;
use super::doubt::Doubt;
use super::objection::Objection;
use super::services::Service;
use crate::applications::{Application, Identifier, Source};
use crate::model::{FileIdentity, OwnerCommand, Risk, Size, Target};
use crate::platform::metadata;

pub(super) struct Verdict<'a> {
    pub application: &'a Application,
    pub name: &'a str,
    pub target: Target,
    pub what_goes: Vec<String>,
    pub size: Size,
    pub doubts: Vec<Doubt>,
    pub services: Vec<Service>,
    pub files_that_stay: Vec<String>,
    pub objection: Option<Objection>,
}

impl<'a> Verdict<'a> {
    pub fn stays(application: &'a Application, objection: Objection) -> Option<Self> {
        let name = find_name(application)?;
        Some(Self {
            application,
            name,
            target: describe_what_stays(application, name)?,
            what_goes: Vec::new(),
            size: application.size,
            doubts: Vec::new(),
            services: Vec::new(),
            files_that_stay: Vec::new(),
            objection: Some(objection),
        })
    }

    pub fn find_risk(&self) -> Risk {
        let risks = self.doubts.iter().map(Doubt::find_risk);
        risks.max().unwrap_or(Risk::Costly)
    }
}

fn describe_what_stays(application: &Application, name: &str) -> Option<Target> {
    if application.source == Source::Bundle {
        let place = application.place.as_deref()?;
        let identity = metadata(place).map(|found| found.identity);
        return Some(describe_bundle(
            place,
            identity.unwrap_or(FileIdentity::NEVER_ASKED),
        ));
    }
    Some(Target::Owner {
        command: OwnerCommand::find_uninstalling(application.source)?,
        command_line: Vec::new(),
        passed_on: Vec::new(),
        extra: vec![name.to_string()],
        place: None,
        also_changes: Vec::new(),
        shown: None,
    })
}

pub(super) fn find_name(application: &Application) -> Option<&str> {
    let source = application.source;
    let is_a_bundle = source == Source::Bundle;
    let mut identifiers = application.identifiers.iter();
    let name = identifiers.find_map(|identifier| match identifier {
        Identifier::StoreFamily(name) if source == Source::Store => Some(name.as_str()),
        Identifier::Package(_) if source == Source::Store => None,
        Identifier::Package(name) | Identifier::SnapName(name) => Some(name),
        Identifier::RegistryKey(key) => Some(&key.name),
        Identifier::BundleId(name) if is_a_bundle => Some(name),
        _ => None,
    });
    name.or(is_a_bundle.then_some(application.name.as_str()))
}
