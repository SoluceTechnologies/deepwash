use std::collections::BTreeSet;
use std::time::SystemTime;

use deepwash_core::model::{CacheLimit, DockerKind, InUse, Item, Risk, Size, State, Target, Tool};
use deepwash_core::providers::docker::EngineKind;

use super::plans::{ONE_DAY, leave_unticked, protect, tell_opening};
use crate::run::EngineSummary;

const LOCAL: &str = "unix:///var/run/made-up.sock";

pub fn build_object(kind: DockerKind, name: &str, size: Size) -> Item {
    let group = match kind {
        DockerKind::Container => "Containers",
        DockerKind::Image => "Images",
        DockerKind::Network => "Networks",
        DockerKind::Volume => "Named volumes",
        DockerKind::BuildCache => "Build cache",
    };
    Item {
        id: format!("{}:{name}@default", kind.name()),
        tool: Tool::Docker,
        group: format!("{group} (default)"),
        label: name.into(),
        details: Vec::new(),
        reasons_not_ticked: Vec::new(),
        target: Target::Docker {
            engine: LOCAL.into(),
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
        size,
        risk: Risk::Safe,
        preselected: true,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

pub fn build_older_cache(moment: SystemTime) -> Item {
    let mut item = build_object(
        DockerKind::BuildCache,
        "records unused for 7 days or more",
        Size::Estimated(1_200_000_000),
    );
    if let Target::Docker { cache_limit, .. } = &mut item.target {
        *cache_limit = Some(CacheLimit::UnusedSince {
            moment,
            shown_age: ONE_DAY * 7,
        });
    }
    item
}

pub fn list_objects() -> Vec<Item> {
    let mut stopped = build_object(DockerKind::Container, "shop-web-1", Size::Exact(2_100_000));
    stopped.risk = Risk::Costly;
    stopped.last_used = Some(tell_opening() - ONE_DAY * 41);
    stopped.details = [
        ("State", "stopped"),
        ("Image", "shop/web:1"),
        ("Stopped", "2026-12-01 10:20 UTC"),
        ("Own files", "2.1 MB"),
        ("Compose project", "shop"),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .into();
    let mut running = build_object(DockerKind::Container, "shop-api-1", Size::Exact(3_000_000));
    running.risk = Risk::Data;
    running.details = vec![("State".into(), "running".into())];
    let mut named = leave_unticked(
        build_object(DockerKind::Image, "shop/web:1", Size::Estimated(90_000_000)),
        Risk::Data,
        "it has a name, and pulling or building it again may not give the same content",
    );
    named.blocked_by = vec![stopped.id.clone()];
    vec![
        protect(running, "it is running", "running"),
        stopped,
        build_object(
            DockerKind::Image,
            "image without a name, 0ld0ld0ld0ld",
            Size::Estimated(640_000_000),
        ),
        named,
        leave_unticked(
            build_object(DockerKind::Volume, "shop_data", Size::Exact(480_000_000)),
            Risk::Data,
            "it may hold data that exists nowhere else",
        ),
        build_older_cache(tell_opening()),
    ]
}

pub fn build_engine(is_local: bool) -> EngineSummary {
    EngineSummary {
        name: if is_local { "default" } else { "production" }.into(),
        address: if is_local {
            LOCAL
        } else {
            "tcp://build.example.net:2376"
        }
        .into(),
        kind: EngineKind::Docker,
        is_local,
        problem: None,
        time: Some(tell_opening()),
    }
}
