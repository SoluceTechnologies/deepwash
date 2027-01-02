use std::path::PathBuf;

use super::doubt::{Doubt, find_caution};
use super::objection::Objection;
use super::survey::Survey;
use crate::exec::{NotOffered, OwnerFolders, OwnerOffer};
use crate::model::{CancelToken, Risk, Size};
use crate::providers::folder_reasons::find_unreadable_part;
use crate::rules::Rule;
use crate::scan::{Measured, Walker};

const LOCAL_DATA: &str = "LOCALAPPDATA";

pub struct CommandOffer<'rules> {
    pub rule: &'rules Rule,
    pub offer: OwnerOffer,
    pub risk: Risk,
    pub objection: Option<Objection>,
    pub doubts: Vec<Doubt>,
}

pub struct FoundCommands<'rules> {
    pub offers: Vec<CommandOffer<'rules>>,
    pub left_alone: Vec<String>,
    pub missing: Vec<String>,
}

impl CommandOffer<'_> {
    pub fn choose_size(&self, folder_holds: Size) -> Size {
        let row = self.offer.row;
        if let Some(size) = self.offer.known_size {
            size
        } else if row.empties_its_whole_place() {
            folder_holds
        } else if row.empties_a_folder() {
            Size::Unknown
        } else {
            folder_holds.as_lower_bound()
        }
    }

    pub fn measure(&self, walker: &Walker, cancel: &CancelToken) -> Option<Measured> {
        let place = self.offer.target.find_path()?;
        if let Some(size) = self.offer.known_size {
            return Some(Measured::told(size));
        }
        Some(walker.measure(place, cancel))
    }

    pub fn list_doubts_from_contents(&self, measured: &Measured) -> Vec<Doubt> {
        if !self.offer.row.may_be_preselected() {
            return Vec::new();
        }
        find_unreadable_part(measured)
            .into_iter()
            .map(Doubt::from)
            .collect()
    }
}

impl Survey<'_> {
    pub fn is_cleaned_by_a_command(&self, rule: &Rule) -> bool {
        let tools = &self.surroundings.owner_tools;
        rule.owner
            .is_some_and(|command| tools.has_program(command, self.system()))
    }

    pub fn explain_unusable_program(&self, rule: &Rule) -> Option<String> {
        if rule
            .places
            .iter()
            .any(|place| place.system == self.system())
        {
            return None;
        }
        let tools = &self.surroundings.owner_tools;
        self.with_folders(|folders| {
            tools.explain_unusable_program(rule.owner?, self.system(), folders)
        })
    }

    pub fn find_commands<'rules>(
        &self,
        rule: &'rules Rule,
    ) -> Result<FoundCommands<'rules>, NotOffered> {
        let command = rule.owner.ok_or(NotOffered::NoProgram)?;
        let tools = &self.surroundings.owner_tools;
        let offers = self
            .with_folders(|folders| tools.search(command, self.system(), folders, self.cancel))?;
        let running = self.find_running_owner(rule);
        let judge = |offer| self.judge(rule, offer, running.clone());
        Ok(FoundCommands {
            offers: offers.found.into_iter().map(judge).collect(),
            left_alone: offers.left_alone,
            missing: offers.missing,
        })
    }

    pub(super) fn with_folders<Answer>(&self, ask: impl FnOnce(&OwnerFolders) -> Answer) -> Answer {
        ask(&OwnerFolders {
            home: self.home(),
            local_data: &self.find_local_data(),
            only_entry: self.find_wanted_name(),
        })
    }

    fn find_local_data(&self) -> PathBuf {
        let moved = (self.surroundings.variables)(LOCAL_DATA).map(PathBuf::from);
        let moved = moved.filter(|folder| folder.is_absolute());
        moved.unwrap_or_else(|| self.home().join("AppData").join("Local"))
    }

    fn judge<'rules>(
        &self,
        rule: &'rules Rule,
        offer: OwnerOffer,
        running: Option<Objection>,
    ) -> CommandOffer<'rules> {
        let row = offer.row;
        let mut doubts: Vec<Doubt> = find_caution(rule).into_iter().collect();
        if row.needs_administrator {
            doubts.push(Doubt::NeedsAdministrator);
        }
        let mut risk = rule.risk;
        if !row.shows_what_goes() {
            doubts.push(Doubt::ProgramDecides(row.program));
            risk = risk.max(Risk::Costly);
        }
        let cannot_run = offer.why_it_cannot_run.clone().map(Objection::CannotRun);
        let place = offer.target.find_path();
        let place = place.filter(|_| row.empties_its_whole_place());
        let objection = cannot_run
            .or(running)
            .or_else(|| self.find_program_inside(place?));
        if objection.is_none() && self.find_programs().is_none() {
            doubts.push(Doubt::ProgramsUnknown);
        }
        CommandOffer {
            rule,
            offer,
            risk,
            objection,
            doubts,
        }
    }
}
