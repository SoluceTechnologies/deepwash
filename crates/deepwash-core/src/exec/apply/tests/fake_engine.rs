use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use super::fixtures::Workshop;
use crate::exec::{EngineError, EngineOps, FoundImage, FoundVolume};
use crate::model::{DockerKind, Item, Size, Target};
use crate::safety::LiveState;
use crate::safety::tests::fixtures::describe_engine_object;

pub const TAGGED_IMAGE: &str = "sha256:1";
pub const CREATED: &str = "2026-01-01T10:00:00Z";
const ADDRESS: &str = "local";
const ONE_DAY: Duration = Duration::from_secs(86_400);
pub const PANICKING: &str = "makes the engine panic";

#[derive(Default)]
pub struct FakeEngine {
    pub address: Option<String>,
    pub states: HashMap<String, LiveState>,
    pub refused: Vec<String>,
    pub gone: Vec<String>,
    pub image_of_name: HashMap<String, String>,
    pub new_tags: Vec<String>,
    pub creation_of_volume: HashMap<String, Option<String>>,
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
        Ok(())
    }

    fn is_gone(&self, name: &str) -> bool {
        self.gone.iter().any(|gone| gone == name)
    }

    pub fn list_calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    pub fn list_removals(&self) -> Vec<String> {
        let mut calls = self.list_calls();
        calls.retain(|call| !call.starts_with("find ") && !call.starts_with("state "));
        calls
    }
}

impl EngineOps for FakeEngine {
    fn address(&self) -> &str {
        self.address.as_deref().unwrap_or(ADDRESS)
    }

    fn container_state(&self, id: &str) -> Result<LiveState, EngineError> {
        self.answer("state", id)?;
        Ok(self.states.get(id).copied().unwrap_or(LiveState::Stopped))
    }

    fn find_image(&self, name: &str) -> Result<Option<FoundImage>, EngineError> {
        self.calls.borrow_mut().push(format!("find {name}"));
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

    fn remove_container(&self, id: &str, force: bool) -> Result<(), EngineError> {
        assert!(!force, "a removal is never forced");
        self.answer("container", id)
    }

    fn remove_image_ref(&self, reference: &str) -> Result<(), EngineError> {
        self.answer("image", reference)
    }

    fn remove_volume(&self, name: &str) -> Result<(), EngineError> {
        self.answer("volume", name)
    }

    fn remove_network(&self, id: &str) -> Result<(), EngineError> {
        self.answer("network", id)
    }

    fn prune_cache(&self, unused_for: Duration) -> Result<u64, EngineError> {
        let days = unused_for.as_secs() / ONE_DAY.as_secs();
        self.answer("cache", &format!("unused for {days} days"))?;
        Ok(1_234)
    }

    fn remove_build_records(&self) -> Result<(), EngineError> {
        self.answer("records", "all")
    }
}

pub fn describe_object(kind: DockerKind, name: &str, references: &[&str]) -> Item {
    Item {
        id: name.into(),
        label: format!("label of {name}"),
        size: Size::Exact(100),
        target: Target::Docker {
            engine: ADDRESS.into(),
            kind,
            id: name.into(),
            refs: references.iter().map(ToString::to_string).collect(),
            created: (kind == DockerKind::Volume).then(|| CREATED.into()),
            unused_for: (kind == DockerKind::BuildCache).then_some(ONE_DAY * 7),
        },
        ..describe_engine_object(kind)
    }
}

pub fn describe_cache(name: &str, days: Option<u32>) -> Item {
    let mut item = describe_object(DockerKind::BuildCache, name, &[]);
    if let Target::Docker { unused_for, .. } = &mut item.target {
        *unused_for = days.map(|days| ONE_DAY * days);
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
