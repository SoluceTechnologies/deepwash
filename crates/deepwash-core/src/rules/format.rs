use serde::Deserialize;

use super::Family;
use crate::model::Risk;
use crate::safety::System;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WrittenRule {
    pub id: String,
    pub name: String,
    pub family: Family,
    #[serde(deserialize_with = "WrittenRisk::deserialize")]
    pub risk: Risk,
    pub caution: Option<String>,
    pub source: WrittenSources,
    #[serde(default)]
    pub paths: BySystem<Vec<String>>,
    pub moved_by: Option<WrittenMove>,
    #[serde(default)]
    pub proof: Vec<String>,
    pub owner: Option<String>,
    #[serde(default)]
    pub skip_if_running: Vec<String>,
    #[serde(default)]
    pub min_age_days: u32,
    #[serde(default)]
    pub keep: Vec<String>,
    #[serde(default)]
    pub unless_it_holds: Vec<String>,
    pub versions: Option<WrittenVersions>,
    #[serde(default)]
    pub elevated: bool,
}

impl WrittenRule {
    pub fn names_no_place(&self) -> bool {
        self.paths.iterate().next().is_none()
            && self.moved_by.is_none()
            && self.proof.is_empty()
            && self.keep.is_empty()
            && self.unless_it_holds.is_empty()
            && self.versions.is_none()
            && self.min_age_days == 0
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WrittenTemplate {
    pub id: String,
    #[serde(deserialize_with = "WrittenRisk::deserialize")]
    pub risk: Risk,
    pub caution: Option<String>,
    pub source: WrittenSources,
    pub user_data: Vec<String>,
    #[serde(default)]
    pub cache_root: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WrittenApplication {
    pub template: String,
    pub id: String,
    pub name: String,
    pub family: Family,
    pub source: WrittenSources,
    pub skip_if_running: Vec<String>,
    pub user_data: BySystem<Vec<String>>,
    #[serde(default)]
    pub cache_root: BySystem<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "'source' must be one text or a list of texts")]
pub(super) enum WrittenSources {
    One(String),
    Several(Vec<String>),
}

#[derive(Deserialize)]
#[serde(remote = "Risk", rename_all = "lowercase")]
enum WrittenRisk {
    Safe,
    Costly,
    Data,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WrittenMove {
    pub variable: String,
    pub replaces: BySystem<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WrittenVersions {
    pub current: Option<BySystem<String>>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BySystem<T> {
    linux: Option<T>,
    macos: Option<T>,
    windows: Option<T>,
}

impl<T> BySystem<T> {
    pub fn iterate(&self) -> impl Iterator<Item = (System, &T)> {
        let systems = [System::Linux, System::MacOs, System::Windows].into_iter();
        systems.filter_map(|system| Some((system, self.get(system)?)))
    }

    pub fn get(&self, system: System) -> Option<&T> {
        let value = match system {
            System::Linux => &self.linux,
            System::MacOs => &self.macos,
            System::Windows => &self.windows,
        };
        value.as_ref()
    }
}

impl BySystem<Vec<String>> {
    pub fn extend(&mut self, system: System, values: impl Iterator<Item = String>) {
        let list = match system {
            System::Linux => &mut self.linux,
            System::MacOs => &mut self.macos,
            System::Windows => &mut self.windows,
        };
        list.get_or_insert_default().extend(values);
    }
}
