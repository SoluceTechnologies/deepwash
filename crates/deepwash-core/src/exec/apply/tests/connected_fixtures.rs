use std::time::Duration;

use serde_json::{Value, json};

use super::fixtures::{Applied, Workshop};
use crate::exec::EngineOps;
use crate::model::{CancelToken, Plan, Selection};
use crate::providers::docker::Engine;
use crate::providers::docker::plan::{DockerOpts, build};
use crate::providers::docker::tests::fake_engine::{FakeEngine, Reply};
#[cfg(unix)]
use crate::providers::docker::tests::fixtures::{allow_long_answers, connect_to, make_host};
use crate::providers::docker::tests::fixtures::{connect, connect_with_limit_for_removals};

const STARTED: &str = "2024-03-01T10:00:00Z";
const FINISHED: &str = "2024-03-01T10:20:30Z";
pub const RESTARTED: &str = "2024-03-02T10:00:00Z";

pub struct Connected {
    pub server: FakeEngine,
    pub engine: Engine,
    pub workshop: Workshop,
    containers: Vec<Value>,
}

impl Connected {
    pub fn new() -> Self {
        let server = FakeEngine::start("1.57");
        let engine = connect(&server).unwrap();
        let mut connected = Self {
            server,
            engine,
            workshop: Workshop::new(),
            containers: Vec::new(),
        };
        connected.fill();
        connected
    }

    pub fn stop_waiting_for_removals_after(&mut self, limit: Duration) {
        self.engine = connect_with_limit_for_removals(&self.server, limit);
    }

    pub fn connect_again(&mut self) {
        self.engine = connect(&self.server).unwrap();
    }

    #[cfg(unix)]
    pub fn connect_through(&mut self, link: &std::path::Path) {
        self.engine = connect_to(&make_host(link), allow_long_answers()).unwrap();
    }

    fn fill(&mut self) {
        self.list_images(&[("sha256:app", &[]), ("sha256:old", &[])]);
        self.list_volumes(&[("data", STARTED), ("logs", STARTED), ("spare", STARTED)]);
        let networks = ["shop", "backend"].map(|name| json!({ "Id": name, "Name": name }));
        self.server.answer("/networks", json!(networks));
        self.add_container("web", "exited", &json!([]), &json!({}));
        for volume in ["data", "logs", "spare"] {
            let route = format!("DELETE /volumes/{volume}");
            self.server.reply(&route, Reply::Nothing(204));
        }
        for network in ["shop", "backend"] {
            let route = format!("DELETE /networks/{network}");
            self.server.reply(&route, Reply::Nothing(204));
        }
    }

    pub fn list_images(&self, images: &[(&str, &[&str])]) {
        let describe = |(id, tags): &(&str, &[&str])| {
            json!({
                "Id": id, "ParentId": "", "RepoTags": tags, "RepoDigests": [],
                "Created": 1_700_000_000, "Size": 900, "SharedSize": 400,
                "Labels": null, "Containers": -1
            })
        };
        let listed: Vec<Value> = images.iter().map(describe).collect();
        let is_dangling = |image: &&Value| image["RepoTags"] == json!([]);
        let dangling: Vec<&Value> = listed.iter().filter(is_dangling).collect();
        self.server.answer("/images/json?dangling", json!(dangling));
        for (id, tags) in images {
            for name in tags.iter().chain([id]) {
                let route = format!("/images/{name}/json");
                let found = json!({ "Id": id, "RepoTags": tags });
                self.server.answer(&route, found);
                let is_a_name_among_others = tags.len() > 1 && tags.last() != Some(name);
                let removed = if is_a_name_among_others {
                    json!([{ "Untagged": name }])
                } else {
                    json!([{ "Untagged": name }, { "Deleted": id }])
                };
                self.server
                    .answer(&format!("DELETE /images/{name}"), removed);
            }
        }
        self.server.answer("/images/json", json!(listed));
    }

    pub fn list_volumes(&self, volumes: &[(&str, &str)]) {
        let describe = |(name, created): &(&str, &str)| {
            json!({
                "Name": name, "Driver": "local", "Mountpoint": format!("/made/up/{name}"),
                "Labels": {}, "Scope": "local", "Options": null, "CreatedAt": created
            })
        };
        let listed: Vec<Value> = volumes.iter().map(describe).collect();
        for volume in &listed {
            let name = volume["Name"].as_str().unwrap();
            self.server
                .answer(&format!("/volumes/{name}"), volume.clone());
        }
        self.server.answer("/volumes", json!({ "Volumes": listed }));
    }

    pub fn add_container(&mut self, id: &str, state: &str, mounts: &Value, networks: &Value) {
        let networks = json!({ "Networks": networks });
        self.containers.push(json!({
            "Id": id, "Names": [format!("/{id}")], "Image": "app:1", "ImageID": "sha256:app",
            "State": state, "Mounts": mounts, "NetworkSettings": networks
        }));
        self.server.answer(
            &format!("/containers/{id}/json"),
            json!({
                "Id": id, "Name": format!("/{id}"), "Image": "sha256:app", "SizeRw": 100,
                "State": { "Status": state, "StartedAt": STARTED, "FinishedAt": FINISHED },
                "Mounts": mounts, "NetworkSettings": networks
            }),
        );
        let route = format!("DELETE /containers/{id}");
        self.server.reply(&route, Reply::Nothing(204));
        self.server
            .answer("/containers/json", json!(self.containers));
    }

    pub fn change_container(&self, id: &str, state: &Value) {
        self.server.answer(
            &format!("/containers/{id}/json"),
            json!({
                "Id": id, "Name": format!("/{id}"), "Image": "sha256:app",
                "State": state, "Mounts": [], "NetworkSettings": { "Networks": {} }
            }),
        );
    }

    pub fn scan(&mut self, all: bool) {
        let snapshot = self.engine.snapshot(&CancelToken::new()).unwrap();
        let options = DockerOpts {
            stopped_days: 7,
            cache_days: 7,
            all,
        };
        self.workshop.plan = build(&snapshot, &options);
    }

    pub fn identify(&self, kind_and_object: &str) -> String {
        format!("{kind_and_object}@{}", self.engine.endpoint().name)
    }

    pub fn remove(&self, chosen: &[&str]) -> Applied {
        let ids: Vec<String> = chosen.iter().map(|object| self.identify(object)).collect();
        let mut selection = Selection::default();
        let refused = selection.tick_what_may_go(&self.workshop.plan, &ids);
        assert!(refused.is_empty(), "{refused:?}");
        self.remove_selected(&selection)
    }

    pub fn remove_selected(&self, selection: &Selection) -> Applied {
        let engine: &dyn EngineOps = &self.engine;
        self.workshop
            .apply_selection(selection, Some(engine), |_| {})
    }

    pub fn list_changes(&self) -> Vec<String> {
        let without_details = |change: String| {
            let (change, _) = change.split_once('?').unwrap_or((&change, ""));
            change.replacen("/v1.57", "", 1)
        };
        let changes = self.server.list_changes().into_iter();
        changes.map(without_details).collect()
    }

    pub fn plan(&self) -> &Plan {
        &self.workshop.plan
    }
}
