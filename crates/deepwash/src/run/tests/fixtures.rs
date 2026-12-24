use std::path::PathBuf;

use deepwash_core::model::{FileIdentity, Item, Method, Risk, Size, State, Target, Tool};

pub fn describe_item(id: &str) -> Item {
    Item {
        id: id.into(),
        tool: Tool::Purge,
        group: "project".into(),
        label: id.into(),
        details: Vec::new(),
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
    }
}
