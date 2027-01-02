use std::path::{Path, PathBuf};

use super::neighbours::{Neighbours, holds_parts};
use super::places::{HOME, Place};
use super::shared::{Claim, judge};
use super::{LeftAlone, LeftoverKind, Remnant, Remnants, Search, Tie};
use crate::applications::{Application, Identifier, Source, TraceKind};
use crate::platform::Kind;
use crate::rules::{RuleBook, Start};
use crate::safety::find_protection;

const MAKER_OF_MACOS: &str = "com.apple";
const PUBLISHER_OF_WINDOWS: &str = "_cw5n1h2txyewy";
const FOLDERS_OF_A_SNAP: [&str; 2] = ["common", "current"];

const PART_OF_THE_SYSTEM: &str = "it belongs to a part of the system";
const ANOTHER_KIND: &str = "it is not what an application would leave under this name";
const NOT_MADE_BY_SNAPD: &str = "it does not hold the folders that snap makes";
const RULES_NOT_READ: &str = "the cleanup rules cannot be read";

impl Search<'_> {
    pub fn find_left_by_what_is_gone(&self, identifier: &Identifier) -> Remnants {
        let mut remnants = Remnants::default();
        let Some((trace, text)) = self.read_well_formed(identifier) else {
            return remnants;
        };
        let doubt = self.find_doubt(identifier, trace, text);
        for place in self.list_places_of(trace) {
            let is_of_the_system = place.path.starts_with('/');
            if place.tie != Tie::Identifier || is_of_the_system {
                continue;
            }
            match self.look_for_a_remnant(place, text, doubt.as_deref()) {
                Ok(None) => {}
                Ok(Some(path)) => remnants.shown.push(Remnant {
                    path,
                    identifier: identifier.clone(),
                }),
                Err(problem) if remnants.left_alone.contains(&problem) => {}
                Err(problem) => remnants.left_alone.push(problem),
            }
        }
        remnants.leave_out_what_is_inside_another();
        remnants
    }

    fn look_for_a_remnant(
        &self,
        place: &Place,
        text: &str,
        doubt: Option<&str>,
    ) -> Result<Option<PathBuf>, LeftAlone> {
        let Some(written) = place.write(text) else {
            return Ok(None);
        };
        let Some(entry) = self.locate(&written)? else {
            return Ok(None);
        };
        let wanted = match place.kind {
            LeftoverKind::Settings => Kind::File,
            LeftoverKind::Cache | LeftoverKind::Data | LeftoverKind::Agent => Kind::Dir,
        };
        let start = if written.start == HOME {
            Start::Home
        } else {
            Start::LocalAppData
        };
        let names: Vec<&str> = written.list_names().collect();
        let objection = doubt
            .map(str::to_string)
            .or_else(|| (entry.kind != wanted).then(|| ANOTHER_KIND.into()))
            .or_else(|| self.find_obstacle(&entry.path))
            .or_else(|| self.find_rule(start, &names));
        if let Some(why) = objection {
            return Err(LeftAlone::new(&entry.path, why));
        }
        if place.trace == TraceKind::SnapData && !self.is_made_by_snapd(&entry.path)? {
            return Err(LeftAlone::new(&entry.path, NOT_MADE_BY_SNAPD));
        }
        Ok(Some(entry.path))
    }

    fn find_doubt(&self, identifier: &Identifier, trace: TraceKind, text: &str) -> Option<String> {
        let gone = Application {
            identifiers: vec![identifier.clone()],
            ..Application::new(name_source(trace), text.into())
        };
        let is_of_the_system = find_protection(self.system, &gone).is_some()
            || holds_parts(text, MAKER_OF_MACOS)
            || text.to_ascii_lowercase().ends_with(PUBLISHER_OF_WINDOWS);
        if is_of_the_system {
            return Some(PART_OF_THE_SYSTEM.into());
        }
        let neighbours = Neighbours::of_nobody(self.list_entries());
        let is_list_whole = self.installed.can_tell_what_is_gone(trace);
        match judge(trace, text, &neighbours, is_list_whole) {
            Claim::Unclear(why) | Claim::Refused(why) => Some(why),
            Claim::Alone if neighbours.find_one_that_begins_with(trace, text).is_some() => {
                Some("the identifier of an installed application begins with this one".into())
            }
            Claim::Alone => neighbours.find_part_of(trace, text).map(|other| {
                let name = &other.name;
                format!("its name holds the identifier of '{name}', which is installed")
            }),
        }
    }

    fn find_rule(&self, start: Start, names: &[&str]) -> Option<String> {
        let Ok(rules) = RuleBook::load() else {
            return Some(RULES_NOT_READ.into());
        };
        let rule = rules.find_around(self.system, start, names)?;
        let name = &rule.name;
        Some(format!(
            "the cleanup rule '{name}' already decides about it"
        ))
    }

    fn is_made_by_snapd(&self, folder: &Path) -> Result<bool, LeftAlone> {
        let listing = self.disk.list(folder)?;
        let names: Vec<&str> = listing.iter().filter_map(|name| name.to_str()).collect();
        let [common, current] = FOLDERS_OF_A_SNAP;
        let is_a_revision = |name: &&str| name.bytes().all(|byte| byte.is_ascii_digit());
        let has_data_of_a_revision = names.contains(&current) || names.iter().any(is_a_revision);
        Ok(names.contains(&common) && has_data_of_a_revision)
    }
}

impl Remnants {
    fn leave_out_what_is_inside_another(&mut self) {
        let all: Vec<_> = self.shown.iter().map(|shown| shown.path.clone()).collect();
        let is_inside = |path: &Path| {
            let mut others = all.iter();
            others.any(|other| path != other && path.starts_with(other))
        };
        self.shown.retain(|shown| !is_inside(&shown.path));
    }
}

fn name_source(trace: TraceKind) -> Source {
    match trace {
        TraceKind::FlatpakData => Source::Flatpak { user: false },
        TraceKind::SnapData => Source::Snap,
        TraceKind::BundleIdentifier => Source::Bundle,
        TraceKind::StoreData => Source::Store,
    }
}
