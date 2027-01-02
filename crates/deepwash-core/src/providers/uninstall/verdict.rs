use super::doubt::Doubt;
use super::objection::Objection;
use crate::applications::{Application, Identifier};
use crate::model::{OwnerCommand, Risk, Size, Target};

pub(super) struct Verdict<'a> {
    pub application: &'a Application,
    pub name: &'a str,
    pub target: Target,
    pub what_goes: Vec<String>,
    pub size: Size,
    pub doubts: Vec<Doubt>,
    pub objection: Option<Objection>,
}

impl<'a> Verdict<'a> {
    pub fn stays(application: &'a Application, objection: Objection) -> Option<Self> {
        let command = OwnerCommand::find_uninstalling(application.source)?;
        let name = find_name(application)?;
        Some(Self {
            application,
            name,
            target: Target::Owner {
                command,
                command_line: Vec::new(),
                passed_on: Vec::new(),
                extra: vec![name.to_string()],
                place: None,
                also_changes: Vec::new(),
                shown: None,
            },
            what_goes: Vec::new(),
            size: application.size,
            doubts: Vec::new(),
            objection: Some(objection),
        })
    }

    pub fn find_risk(&self) -> Risk {
        let risks = self.doubts.iter().map(Doubt::find_risk);
        risks.max().unwrap_or(Risk::Costly)
    }
}

pub(super) fn find_name(application: &Application) -> Option<&str> {
    let mut identifiers = application.identifiers.iter();
    identifiers.find_map(|identifier| match identifier {
        Identifier::Package(name) | Identifier::SnapName(name) => Some(name.as_str()),
        _ => None,
    })
}
