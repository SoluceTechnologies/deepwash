use std::collections::BTreeSet;

use crate::model::{
    DockerKind, Item, Plan, Risk, Selection, SelectionError, Size, State, Target, Tool,
};

pub fn build_item(id: &str) -> Item {
    Item {
        id: id.into(),
        tool: Tool::Docker,
        group: "group".into(),
        label: format!("label-{id}"),
        details: Vec::new(),
        target: Target::Docker {
            engine: "engine".into(),
            kind: DockerKind::Image,
            id: id.into(),
            refs: BTreeSet::new(),
            created: None,
        },
        size: Size::Exact(1),
        risk: Risk::Safe,
        preselected: false,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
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
        notes: Vec::new(),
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
