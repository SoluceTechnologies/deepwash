use std::collections::BTreeSet;
use std::path::PathBuf;

use deepwash_core::model::{
    DockerKind, FileIdentity, InUse, Item, Method, Risk, Size, State, Target, Tool,
};
use deepwash_core::providers::docker::EngineKind;

use crate::run::EngineSummary;

pub fn describe_item(id: &str) -> Item {
    Item {
        id: id.into(),
        tool: Tool::Purge,
        group: "project".into(),
        label: id.into(),
        details: Vec::new(),
        reasons_not_ticked: Vec::new(),
        target: Target::Path {
            path: PathBuf::from(id),
            root: PathBuf::new(),
            identity: FileIdentity {
                volume: 1,
                file: 1,
                created: None,
            },
            method: Method::Delete,
        },
        size: Size::Exact(10),
        risk: Risk::Safe,
        preselected: true,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

pub fn describe_object(kind: DockerKind, group: &str, name: &str, bytes: u64) -> Item {
    Item {
        tool: Tool::Docker,
        group: group.into(),
        size: Size::Exact(bytes),
        target: Target::Docker {
            engine: "unix:///run/docker.sock".into(),
            engine_identity: Some("made-up".into()),
            kind,
            id: name.into(),
            refs: BTreeSet::new(),
            digests: BTreeSet::new(),
            created: None,
            cache_limit: None,
            consent: None,
            used_elsewhere: InUse::No,
        },
        ..describe_item(name)
    }
}

pub fn describe_engine(kind: EngineKind, address: &str) -> EngineSummary {
    EngineSummary {
        name: "default".into(),
        address: address.into(),
        kind,
        is_local: true,
        problem: None,
        time: None,
    }
}
