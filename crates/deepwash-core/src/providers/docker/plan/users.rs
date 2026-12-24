use std::collections::{BTreeMap, HashMap};

use super::containers::{find_protection, name_state};
use super::draft::Draft;
use super::names::list_some_names;
use super::reason::Reason;
use crate::model::DockerKind;
use crate::providers::docker::snapshot::identifies_its_images;
use crate::providers::docker::{ContainerInfo, InUse, Snapshot};

pub struct Users<'scan> {
    by_object: HashMap<&'scan str, Vec<&'scan ContainerInfo>>,
    are_all_known: bool,
}

impl<'scan> Users<'scan> {
    pub fn of_images(snapshot: &'scan Snapshot) -> Self {
        let kind = snapshot.endpoint.kind;
        let list_images = |container: &'scan ContainerInfo| {
            let mounted = container.mounted_images.iter().flatten();
            let mounted = mounted.filter_map(|image| image.id.as_ref());
            container.image_id.iter().chain(mounted).collect()
        };
        Self::read(&snapshot.containers, list_images, |container| {
            identifies_its_images(container, kind)
        })
    }

    pub fn of_volumes(snapshot: &'scan Snapshot) -> Self {
        Self::read(
            &snapshot.containers,
            |container| container.volumes.iter().flatten().collect(),
            |container| container.volumes.is_some(),
        )
    }

    pub fn of_networks(snapshot: &'scan Snapshot) -> Self {
        Self::read(
            &snapshot.containers,
            |container| container.networks.iter().flatten().collect(),
            |container| container.networks.is_some(),
        )
    }

    fn read(
        containers: &'scan [ContainerInfo],
        list_objects: impl Fn(&'scan ContainerInfo) -> Vec<&'scan String>,
        says_all_it_uses: impl Fn(&ContainerInfo) -> bool,
    ) -> Self {
        let mut by_object: HashMap<&str, Vec<&ContainerInfo>> = HashMap::new();
        for container in containers {
            for object in list_objects(container) {
                by_object.entry(object).or_default().push(container);
            }
        }
        Self {
            by_object,
            are_all_known: containers.iter().all(says_all_it_uses),
        }
    }

    pub fn judge(
        &self,
        draft: &mut Draft,
        (in_use, used_elsewhere): (InUse, InUse),
        names_of_object: &[&str],
    ) {
        let users = self.find(names_of_object);
        if users.is_empty() {
            match in_use {
                InUse::Yes => draft.protection = Some(self.explain_unlisted_use()),
                InUse::Unknown => draft.doubts.push(Reason::UseUnknown),
                InUse::No => {}
            }
            return;
        }
        let names: Vec<&str> = users.iter().map(|user| user.name.as_str()).collect();
        let names = list_some_names(&names);
        draft.details.push(("Used by", names.clone()));
        draft.blockers = users
            .iter()
            .map(|user| (DockerKind::Container, user.id.clone()))
            .collect();
        let mut users = users.iter();
        match users.find(|user| find_protection(user.state).is_some()) {
            Some(active) => {
                draft.protection = Some(Reason::UsedByActiveContainer {
                    name: active.name.clone(),
                    state: name_state(active.state),
                });
            }
            None => draft.doubts.push(Reason::UsedByContainers(names)),
        }
        if !self.are_all_known {
            draft.doubts.push(Reason::MayHaveOtherUsers);
        } else if used_elsewhere == InUse::Unknown {
            draft.doubts.push(Reason::OtherUseUnknown);
        }
        if used_elsewhere == InUse::Yes && draft.protection.is_none() {
            draft.protection = Some(self.explain_unlisted_use());
        }
    }

    fn explain_unlisted_use(&self) -> Reason {
        if self.are_all_known {
            Reason::UsedByUnlisted
        } else {
            Reason::UsedByUnclear
        }
    }

    fn find(&self, names_of_object: &[&str]) -> Vec<&'scan ContainerInfo> {
        let names = names_of_object.iter();
        let users = names.filter_map(|name| self.by_object.get(name)).flatten();
        let by_id: BTreeMap<&str, &ContainerInfo> =
            users.map(|user| (user.id.as_str(), *user)).collect();
        by_id.into_values().collect()
    }
}
