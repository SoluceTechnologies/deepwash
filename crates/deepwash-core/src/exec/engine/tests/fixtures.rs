use serde_json::{Value, json};

use crate::exec::{EngineError, EngineOps, ImageRemoval};
use crate::model::{CacheAge, CacheLimit, ContainerConsent, DockerKind, InUse, Item, Size, Target};
use crate::providers::docker::Engine;
use crate::providers::docker::tests::fake_engine::{FakeEngine, Reply};
use crate::providers::docker::tests::fixtures::connect;
use crate::safety::tests::fixtures::{SHOWN_RUN, TemporaryHome, describe_engine_object};
use crate::safety::{Cleared, LiveState};

pub const PERMITTED: &str = "sha256:abc";

pub fn start_connected(api_version: &str) -> (FakeEngine, Engine) {
    let server = FakeEngine::start(api_version);
    let engine = connect(&server).unwrap();
    (server, engine)
}

pub fn clear_running_container() -> Cleared {
    let mut item = describe_engine_object(DockerKind::Container);
    if let Target::Docker { consent, .. } = &mut item.target {
        *consent = Some(ContainerConsent::EvenRunning);
    }
    clear(&item, LiveState::Running)
}

pub fn clear_object(engine: &Engine, wanted: DockerKind, name: &str) -> Cleared {
    let limit = (wanted == DockerKind::BuildCache).then_some(CacheLimit::EveryUnusedRecord);
    clear_object_with(engine, wanted, name, limit)
}

pub fn clear_cache(engine: &Engine, limit: CacheLimit) -> Cleared {
    clear_object_with(engine, DockerKind::BuildCache, "older", Some(limit))
}

fn clear_object_with(
    connected: &Engine,
    wanted: DockerKind,
    name: &str,
    limit: Option<CacheLimit>,
) -> Cleared {
    let mut item = describe_engine_object(wanted);
    if let Target::Docker {
        engine,
        id,
        refs,
        cache_limit,
        ..
    } = &mut item.target
    {
        *engine = connected.address().into();
        *id = name.into();
        refs.clear();
        *cache_limit = limit;
    }
    let live = match wanted {
        DockerKind::Container => LiveState::Stopped(SHOWN_RUN),
        DockerKind::BuildCache => LiveState::NotApplicable,
        DockerKind::Image | DockerKind::Network | DockerKind::Volume => {
            LiveState::Listed(InUse::No)
        }
    };
    clear(&item, live)
}

fn clear(item: &Item, live: LiveState) -> Cleared {
    let gate = TemporaryHome::new().open_gate();
    gate.check_engine(item, &live).unwrap()
}

pub fn remove_container(engine: &Engine, id: &str) -> Result<(), EngineError> {
    engine.remove_container(&clear_object(engine, DockerKind::Container, id))
}

pub fn remove_image(engine: &Engine, reference: &str) -> Result<ImageRemoval, EngineError> {
    let cleared = clear_object(engine, DockerKind::Image, reference);
    engine.remove_image_ref(&cleared, reference)
}

pub fn remove_volume(engine: &Engine, name: &str) -> Result<(), EngineError> {
    engine.remove_volume(&clear_object(engine, DockerKind::Volume, name))
}

pub fn remove_network(engine: &Engine, id: &str) -> Result<(), EngineError> {
    engine.remove_network(&clear_object(engine, DockerKind::Network, id))
}

pub fn remove_every_cache_record(engine: &Engine) -> Result<Size, EngineError> {
    let cleared = clear_cache(engine, CacheLimit::EveryUnusedRecord);
    engine.prune_cache(&cleared, CacheAge::EveryAge)
}

pub struct Removal {
    pub route: &'static str,
    pub done: Reply,
    pub run: fn(&Engine) -> Result<(), EngineError>,
}

pub fn list_removals() -> [Removal; 6] {
    [
        Removal {
            route: "DELETE /containers/one",
            done: Reply::Nothing(204),
            run: |engine| remove_container(engine, "one"),
        },
        Removal {
            route: "DELETE /containers/sha256:abc",
            done: Reply::Nothing(204),
            run: |engine| {
                let cleared = clear_running_container();
                engine.remove_running_container(cleared.force_permit().unwrap())
            },
        },
        Removal {
            route: "DELETE /images/app:1",
            done: Reply::Json(200, describe_deleted_image()),
            run: |engine| remove_image(engine, "app:1").map(|_| ()),
        },
        Removal {
            route: "DELETE /volumes/data",
            done: Reply::Nothing(204),
            run: |engine| remove_volume(engine, "data"),
        },
        Removal {
            route: "DELETE /networks/net1",
            done: Reply::Nothing(204),
            run: |engine| remove_network(engine, "net1"),
        },
        Removal {
            route: "POST /build/prune",
            done: Reply::Json(200, json!({ "CachesDeleted": [], "SpaceReclaimed": 5 })),
            run: |engine| remove_every_cache_record(engine).map(|_| ()),
        },
    ]
}

pub fn describe_deleted_image() -> Value {
    json!([{ "Untagged": "app:1" }, { "Deleted": "sha256:1" }])
}

pub fn refuse_with(status: u16) -> Reply {
    Reply::Json(status, json!({ "message": "a made-up\u{1b} reason" }))
}
