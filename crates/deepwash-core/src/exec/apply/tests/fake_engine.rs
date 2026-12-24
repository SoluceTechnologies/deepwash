use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, SystemTime};

use super::fixtures::Workshop;
use crate::exec::{CurrentUses, EngineError, EngineOps, FoundImage, FoundVolume, ImageRemoval};
use crate::model::{
    CacheAge, CacheLimit, CancelToken, ContainerConsent, DockerKind, InUse, Item, Plan, Size,
    Target,
};
use crate::providers::docker::plan::tests::fixtures::now;
use crate::safety::tests::fixtures::{SHOWN_RUN, describe_engine_object};
use crate::safety::{Cleared, LiveState};
use crate::units::format_date;

pub const TAGGED_IMAGE: &str = "sha256:1";
pub const CREATED: &str = "2026-01-01T10:00:00Z";
const ADDRESS: &str = "local";
pub const PANICKING: &str = "makes the engine panic";

#[derive(Default)]
pub struct FakeEngine {
    pub address: Option<String>,
    pub identities: RefCell<Vec<Option<String>>>,
    pub states: HashMap<String, LiveState>,
    pub refused: Vec<String>,
    pub failures: HashMap<String, EngineError>,
    pub gone: Vec<String>,
    pub unanswered: HashMap<String, EngineError>,
    pub hides_its_time: bool,
    pub keeps_untagged_images: bool,
    pub whole_image_goes_with: Option<String>,
    pub image_of_name: HashMap<String, String>,
    pub new_tags: Vec<String>,
    pub new_digests: Vec<String>,
    pub creation_of_volume: HashMap<String, Option<String>>,
    pub uses: HashMap<String, Option<InUse>>,
    pub new_uses: HashMap<String, InUse>,
    pub uses_failure: Option<EngineError>,
    pub cancels_at_the_uses: Option<CancelToken>,
    pub listed: RefCell<CurrentUses>,
    pub calls: RefCell<Vec<String>>,
}

impl FakeEngine {
    fn answer(&self, call: &str, name: &str) -> Result<(), EngineError> {
        self.calls.borrow_mut().push(format!("{call} {name}"));
        assert!(name != PANICKING, "a defect of the engine");
        if self.refused.iter().any(|refused| refused == name) {
            return Err(EngineError::Refused {
                message: format!("{name} is in\u{1b} use"),
            });
        }
        let failure = self.failures.get(name).filter(|_| call != "state");
        failure.cloned().map_or(Ok(()), Err)
    }

    fn is_gone(&self, name: &str) -> bool {
        self.gone.iter().any(|gone| gone == name)
    }

    pub fn hold_objects_of(&self, plan: &Plan) {
        let targets = plan.items.iter().filter_map(|item| match &item.target {
            Target::Docker { kind, id, .. } => Some((*kind, id.clone())),
            Target::Path { .. } => None,
        });
        let find_use = |(kind, id): (DockerKind, String)| {
            let in_use = self.uses.get(&id).copied().unwrap_or(Some(InUse::No))?;
            Some(((kind, id), in_use))
        };
        *self.listed.borrow_mut() = targets.filter_map(find_use).collect();
    }

    fn list_new_uses(&self) -> CurrentUses {
        let mut listed = self.listed.borrow().clone();
        for ((_, id), in_use) in &mut listed {
            *in_use = self.new_uses.get(id).copied().unwrap_or(*in_use);
        }
        listed
    }

    pub fn list_every_call(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    pub fn list_calls(&self) -> Vec<String> {
        let mut calls = self.list_every_call();
        calls.retain(|call| call != "identity");
        calls
    }

    pub fn list_removals(&self) -> Vec<String> {
        let mut calls = self.list_calls();
        let is_question = |call: &String| {
            call == "uses"
                || call == "time"
                || call.starts_with("find ")
                || call.starts_with("state ")
        };
        calls.retain(|call| !is_question(call));
        calls
    }
}

impl EngineOps for FakeEngine {
    fn address(&self) -> &str {
        self.address.as_deref().unwrap_or(ADDRESS)
    }

    fn read_identity(&self) -> Result<Option<String>, EngineError> {
        self.calls.borrow_mut().push("identity".into());
        let mut identities = self.identities.borrow_mut();
        Ok(identities.pop().unwrap_or(Some("made-up".into())))
    }

    fn read_time(&self) -> Result<Option<SystemTime>, EngineError> {
        self.calls.borrow_mut().push("time".into());
        Ok((!self.hides_its_time).then_some(now()))
    }

    fn container_state(&self, id: &str) -> Result<LiveState, EngineError> {
        self.answer("state", id)?;
        Ok(self
            .states
            .get(id)
            .copied()
            .unwrap_or(LiveState::Stopped(SHOWN_RUN)))
    }

    fn read_uses(&self, _cancel: &CancelToken) -> Result<CurrentUses, EngineError> {
        let was_asked_before = self.calls.borrow().iter().any(|call| call == "uses");
        self.calls.borrow_mut().push("uses".into());
        if let Some(cancel) = &self.cancels_at_the_uses {
            cancel.cancel();
        }
        match &self.uses_failure {
            Some(failure) => Err(failure.clone()),
            None if was_asked_before => Ok(self.list_new_uses()),
            None => Ok(self.listed.borrow().clone()),
        }
    }

    fn find_image(&self, name: &str) -> Result<Option<FoundImage>, EngineError> {
        self.calls.borrow_mut().push(format!("find {name}"));
        if let Some(failure) = self.unanswered.get(name) {
            return Err(failure.clone());
        }
        if self.is_gone(name) {
            return Ok(None);
        }
        let is_identifier = name.starts_with("sha256:");
        let usual = if is_identifier { name } else { TAGGED_IMAGE };
        Ok(Some(FoundImage {
            id: self
                .image_of_name
                .get(name)
                .map_or(usual, String::as_str)
                .into(),
            tags: self.new_tags.clone(),
            digests: self.new_digests.clone(),
        }))
    }

    fn find_volume(&self, name: &str) -> Result<Option<FoundVolume>, EngineError> {
        self.calls.borrow_mut().push(format!("find {name}"));
        if self.is_gone(name) {
            return Ok(None);
        }
        let created = self.creation_of_volume.get(name).cloned();
        Ok(Some(FoundVolume {
            created: created.unwrap_or_else(|| Some(CREATED.into())),
        }))
    }

    fn remove_container(&self, cleared: &Cleared) -> Result<(), EngineError> {
        self.answer("container", read_name(cleared))
    }

    fn remove_running_container(&self, cleared: &Cleared) -> Result<(), EngineError> {
        let permit = cleared.force_permit().unwrap();
        self.answer("running container", permit.container())
    }

    fn remove_image_ref(
        &self,
        cleared: &Cleared,
        reference: &str,
    ) -> Result<ImageRemoval, EngineError> {
        self.answer("image", reference)?;
        let last_name = self.whole_image_goes_with.as_deref();
        let last_name = last_name.or_else(|| read_last_reference(cleared));
        let is_last = last_name.is_none_or(|last| last == reference);
        if self.keeps_untagged_images || !is_last {
            return Ok(ImageRemoval::OnlyTheName);
        }
        Ok(ImageRemoval::WholeImage)
    }

    fn remove_volume(&self, cleared: &Cleared) -> Result<(), EngineError> {
        self.answer("volume", read_name(cleared))
    }

    fn remove_network(&self, cleared: &Cleared) -> Result<(), EngineError> {
        self.answer("network", read_name(cleared))
    }

    fn prune_cache(&self, _cleared: &Cleared, unused_for: CacheAge) -> Result<Size, EngineError> {
        let records = match unused_for {
            CacheAge::EveryAge => "every unused record".into(),
            CacheAge::SecondsOrMore(seconds) => {
                let last_use = now() - Duration::from_secs(seconds.get());
                format!("unused since {}", format_date(last_use))
            }
        };
        self.answer("cache", &records)?;
        Ok(Size::Estimated(1_234))
    }
}

fn read_name(cleared: &Cleared) -> &str {
    match cleared.target() {
        Target::Docker { id, .. } => id,
        Target::Path { .. } => panic!("an engine object was expected"),
    }
}

fn read_last_reference(cleared: &Cleared) -> Option<&str> {
    match cleared.target() {
        Target::Docker { refs, .. } => refs.last().map(String::as_str),
        Target::Path { .. } => None,
    }
}

pub fn describe_object(kind: DockerKind, name: &str, references: &[&str]) -> Item {
    Item {
        id: name.into(),
        label: format!("label of {name}"),
        size: Size::Exact(100),
        target: Target::Docker {
            engine: ADDRESS.into(),
            engine_identity: Some("made-up".into()),
            kind,
            id: name.into(),
            refs: references.iter().map(ToString::to_string).collect(),
            digests: BTreeSet::new(),
            created: (kind == DockerKind::Volume).then(|| CREATED.into()),
            cache_limit: (kind == DockerKind::BuildCache).then_some(CacheLimit::EveryUnusedRecord),
            consent: (kind == DockerKind::Container)
                .then_some(ContainerConsent::OnlyStopped(SHOWN_RUN)),
            used_elsewhere: InUse::No,
        },
        ..describe_engine_object(kind)
    }
}

pub fn describe_container_agreed_to(name: &str, given: Option<ContainerConsent>) -> Item {
    let mut item = describe_object(DockerKind::Container, name, &[]);
    if let Target::Docker { consent, .. } = &mut item.target {
        *consent = given;
    }
    item
}

pub fn describe_cache(name: &str, limit: Option<CacheLimit>) -> Item {
    let mut item = describe_object(DockerKind::BuildCache, name, &[]);
    if let Target::Docker { cache_limit, .. } = &mut item.target {
        *cache_limit = limit;
    }
    item
}

pub fn list_objects(objects: &[(DockerKind, &str)]) -> Workshop {
    let mut workshop = Workshop::new();
    for (kind, name) in objects {
        workshop.add_item(describe_object(*kind, name, &[]));
    }
    workshop
}
