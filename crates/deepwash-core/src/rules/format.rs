use serde::Deserialize;
use serde::de::IgnoredAny;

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
    pub owner: Option<IgnoredAny>,
    #[serde(default)]
    pub skip_if_running: Vec<String>,
    #[serde(default)]
    pub min_age_days: u32,
    #[serde(default)]
    pub keep: Vec<String>,
    pub versions: Option<WrittenVersions>,
    #[serde(default)]
    pub elevated: bool,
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
        let values = [
            (System::Linux, &self.linux),
            (System::MacOs, &self.macos),
            (System::Windows, &self.windows),
        ];
        let values = values.into_iter();
        values.filter_map(|(system, value)| Some((system, value.as_ref()?)))
    }
}
