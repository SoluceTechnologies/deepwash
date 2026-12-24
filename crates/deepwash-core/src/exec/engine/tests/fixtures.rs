use serde_json::{Value, json};

use crate::exec::{EngineError, EngineOps};
use crate::model::{CacheAge, ContainerConsent, DockerKind, Target};
use crate::providers::docker::Engine;
use crate::providers::docker::tests::fake_engine::{FakeEngine, Reply};
use crate::providers::docker::tests::fixtures::connect;
use crate::safety::tests::fixtures::{TemporaryHome, describe_engine_object};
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
    let gate = TemporaryHome::new().open_gate();
    gate.check_engine(&item, &LiveState::Running).unwrap()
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
            run: |engine| engine.remove_container("one"),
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
            run: |engine| engine.remove_image_ref("app:1").map(|_| ()),
        },
        Removal {
            route: "DELETE /volumes/data",
            done: Reply::Nothing(204),
            run: |engine| engine.remove_volume("data"),
        },
        Removal {
            route: "DELETE /networks/net1",
            done: Reply::Nothing(204),
            run: |engine| engine.remove_network("net1"),
        },
        Removal {
            route: "POST /build/prune",
            done: Reply::Json(200, json!({ "CachesDeleted": [], "SpaceReclaimed": 5 })),
            run: |engine| engine.prune_cache(CacheAge::EveryAge).map(|_| ()),
        },
    ]
}

pub fn describe_deleted_image() -> Value {
    json!([{ "Untagged": "app:1" }, { "Deleted": "sha256:1" }])
}

pub fn refuse_with(status: u16) -> Reply {
    Reply::Json(status, json!({ "message": "a made-up\u{1b} reason" }))
}
