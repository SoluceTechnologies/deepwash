use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::model::{
    DockerKind, FileIdentity, InUse, Item, Method, Plan, Risk, Selection, SelectionError, Size,
    State, Target, Tool,
};

pub fn build_item(id: &str) -> Item {
    Item {
        id: id.into(),
        tool: Tool::Docker,
        group: "group".into(),
        label: format!("label-{id}"),
        details: Vec::new(),
        reasons_not_ticked: Vec::new(),
        target: Target::Docker {
            engine: "engine".into(),
            engine_identity: Some("made-up".into()),
            kind: DockerKind::Image,
            id: id.into(),
            refs: BTreeSet::new(),
            digests: BTreeSet::new(),
            created: None,
            cache_limit: None,
            consent: None,
            used_elsewhere: InUse::No,
        },
        size: Size::Exact(1),
        risk: Risk::Safe,
        preselected: false,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

pub fn build_folder(names: &[&str], size: u64) -> Item {
    let path: PathBuf = names.iter().collect();
    Item {
        id: names.join(">"),
        label: names.last().unwrap().to_string(),
        target: Target::Path {
            path,
            root: PathBuf::new(),
            identity: FileIdentity {
                volume: 1,
                file: 1,
                created: None,
            },
            method: Method::Delete,
        },
        size: Size::Exact(size),
        preselected: true,
        ..build_item("folder")
    }
}

pub fn build_preselected_item(id: &str) -> Item {
    Item {
        preselected: true,
        ..build_item(id)
    }
}

pub fn build_blocked_item(id: &str, blocker_id: &str) -> Item {
    Item {
        blocked_by: vec![blocker_id.into()],
        ..build_item(id)
    }
}

pub fn build_plan(items: impl IntoIterator<Item = Item>) -> Plan {
    Plan {
        items: items.into_iter().collect(),
        ..Plan::default()
    }
}

pub fn to_ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

pub fn list_ticked_ids(selection: &Selection) -> Vec<&str> {
    let mut ticked_ids: Vec<&str> = selection.iterate_ticked_ids().collect();
    ticked_ids.sort_unstable();
    ticked_ids
}

pub fn build_chain_listed_backwards() -> Plan {
    build_plan([
        build_blocked_item("base-image", "image"),
        build_blocked_item("image", "container"),
        build_item("container"),
    ])
}

pub fn build_never_tickable_plan() -> Plan {
    build_plan([
        build_blocked_item("in-cycle", "also-in-cycle"),
        build_blocked_item("also-in-cycle", "in-cycle"),
        build_blocked_item("blocks-itself", "blocks-itself"),
        build_blocked_item("missing-blocker", "gone"),
        build_blocked_item("behind-cycle", "in-cycle"),
    ])
}

pub fn build_blocked_error(label: &str, blockers: &[&str]) -> SelectionError {
    SelectionError::Blocked {
        label: label.into(),
        blockers: to_ids(blockers),
    }
}
