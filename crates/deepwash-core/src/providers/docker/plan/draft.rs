use std::collections::BTreeSet;
use std::time::SystemTime;

use super::identity::{identify, name_group};
use super::reason::Reason;
use crate::model::{
    CacheLimit, ContainerConsent, DockerKind, InUse, Item, Risk, Size, State, Target, Tool,
    WhyNotAvailable, WhyNotTicked,
};
use crate::providers::docker::Snapshot;
use crate::sanitize::escape_text;

pub struct Draft {
    pub kind: DockerKind,
    pub object: String,
    pub section: &'static str,
    pub label: String,
    pub references: BTreeSet<String>,
    pub digests: BTreeSet<String>,
    pub created: Option<String>,
    pub cache_limit: Option<CacheLimit>,
    pub consent: Option<ContainerConsent>,
    pub used_elsewhere: InUse,
    pub details: Vec<(&'static str, String)>,
    pub size: Size,
    pub risk: Risk,
    pub last_used: Option<SystemTime>,
    pub protection: Option<Reason>,
    pub doubts: Vec<Reason>,
    pub blockers: Vec<(DockerKind, String)>,
}

impl Draft {
    pub fn new(kind: DockerKind, object: &str, section: &'static str, label: String) -> Self {
        Self {
            kind,
            object: object.into(),
            section,
            label,
            references: BTreeSet::new(),
            digests: BTreeSet::new(),
            created: None,
            cache_limit: None,
            consent: None,
            used_elsewhere: InUse::No,
            details: Vec::new(),
            size: Size::Unknown,
            risk: Risk::Data,
            last_used: None,
            protection: None,
            doubts: Vec::new(),
            blockers: Vec::new(),
        }
    }

    pub fn may_be_ticked(&self) -> bool {
        self.protection.is_none() && self.doubts.is_empty()
    }

    pub fn finish(self, snapshot: &Snapshot, takes_everything: bool) -> Item {
        let engine = &snapshot.endpoint;
        let objection = snapshot.objection.as_deref().unwrap_or_default();
        let is_refused = snapshot.objection.is_some();
        let preselected = !is_refused && (takes_everything || self.may_be_ticked());
        let (state, overruled) = match self.protection {
            _ if is_refused => (State::Skipped(clean(objection).into()), None),
            Some(reason) if !takes_everything => {
                let text = clean(&reason.to_string());
                let why = WhyNotAvailable::new(text, reason.say_in_short());
                (State::Protected(why), None)
            }
            protection => (State::Available, protection),
        };
        let details = self.details.into_iter();
        let details = details.map(|(name, value)| (name.to_string(), clean(&value)));
        let reasons = overruled.into_iter().chain(self.doubts);
        let reasons =
            reasons.map(|reason| WhyNotTicked::new(clean(&reason.to_string()), reason.weigh()));
        let blockers = self.blockers.iter();
        Item {
            id: identify(self.kind, &self.object, engine),
            tool: Tool::Docker,
            group: clean(&name_group(self.section, engine)),
            label: clean(&self.label),
            details: details.collect(),
            reasons_not_ticked: reasons.collect(),
            size: self.size,
            risk: self.risk,
            preselected,
            state,
            last_used: self.last_used,
            stops_first: Vec::new(),
            blocked_by: blockers
                .map(|(kind, object)| identify(*kind, object, engine))
                .collect(),
            target: Target::Docker {
                engine: engine.host.clone(),
                engine_identity: snapshot.engine_identity.clone(),
                kind: self.kind,
                id: self.object,
                refs: self.references,
                digests: self.digests,
                created: self.created,
                cache_limit: self.cache_limit,
                consent: self.consent,
                used_elsewhere: self.used_elsewhere,
            },
        }
    }
}

fn clean(text: &str) -> String {
    escape_text(text.as_ref())
}
