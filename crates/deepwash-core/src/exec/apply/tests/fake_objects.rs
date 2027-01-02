use std::collections::BTreeSet;

use super::fake_engine::{ADDRESS, CREATED};
use super::fixtures::Workshop;
use crate::model::{CacheLimit, ContainerConsent, DockerKind, InUse, Item, Size, Target};
use crate::safety::tests::fixtures::{SHOWN_RUN, describe_engine_object};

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
