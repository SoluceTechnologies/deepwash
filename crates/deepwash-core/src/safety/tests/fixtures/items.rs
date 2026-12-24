use std::collections::BTreeSet;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::model::{
    ContainerConsent, DockerKind, InUse, Item, LastRun, Method, Risk, Size, State, Target, Tool,
};
use crate::platform::metadata;

pub fn describe_folder(path: &Path, root: &Path) -> Item {
    let target = Target::Path {
        path: path.to_path_buf(),
        root: root.to_path_buf(),
        identity: metadata(path).unwrap().identity,
        method: Method::Delete,
    };
    make_item(Tool::Purge, target)
}

pub const SHOWN_RUN: LastRun = LastRun::Ended {
    started: Some(UNIX_EPOCH),
    finished: Some(UNIX_EPOCH),
};

pub fn describe_engine_object(kind: DockerKind) -> Item {
    let target = Target::Docker {
        engine: "local".into(),
        engine_identity: Some("made-up".into()),
        kind,
        id: "sha256:abc".into(),
        refs: ["app:latest".into()].into(),
        digests: BTreeSet::new(),
        created: None,
        cache_limit: None,
        consent: (kind == DockerKind::Container)
            .then_some(ContainerConsent::OnlyStopped(SHOWN_RUN)),
        used_elsewhere: InUse::No,
    };
    make_item(Tool::Docker, target)
}

fn make_item(tool: Tool, target: Target) -> Item {
    Item {
        id: "item".into(),
        tool,
        group: "group".into(),
        label: "label".into(),
        details: Vec::new(),
        target,
        size: Size::Exact(1),
        risk: Risk::Safe,
        preselected: true,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
    }
}

pub fn with_method(item: Item, wanted: Method) -> Item {
    let Target::Path {
        path,
        root,
        identity,
        ..
    } = item.target
    else {
        panic!("only a path has a method");
    };
    Item {
        target: Target::Path {
            path,
            root,
            identity,
            method: wanted,
        },
        ..item
    }
}
