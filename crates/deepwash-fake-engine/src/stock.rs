use serde_json::{Value, json};

use crate::clock::write_present_time;
use crate::{FakeEngine, Reply};

pub const STOPPED: &str = "5709ed0000000000000000000000000000000000000000000000000000000001";
pub const RUNNING: &str = "a11ce00000000000000000000000000000000000000000000000000000000002";
pub const ANONYMOUS_VOLUME: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const MUST_BE_FORCED: &str =
    "conflict: unable to delete it (must be forced) - image is referenced in multiple repositories";
const LONG_AGO: &str = "2024-03-01T10:00:00Z";
const LONG_AGO_TOO: &str = "2024-03-01T10:20:30Z";

pub struct Stock {
    pub containers: Vec<Value>,
    pub images: Vec<Value>,
    pub volumes: Vec<Value>,
    pub networks: Vec<Value>,
    pub cache: Vec<Value>,
}

impl Stock {
    pub fn empty() -> Self {
        Self {
            containers: Vec::new(),
            images: Vec::new(),
            volumes: Vec::new(),
            networks: Vec::new(),
            cache: Vec::new(),
        }
    }

    pub fn usual() -> Self {
        let network = |id: &str, name: &str| json!({ "Id": id, "Name": name, "Scope": "local" });
        Self {
            containers: vec![
                describe_container(STOPPED, "shop-web-1", "exited", "shop/web:1"),
                describe_container(RUNNING, "shop-api-1", "running", "shop/api:1"),
            ],
            images: vec![
                describe_image("sha256:shop/web:1", &["shop/web:1"], 90_000_000),
                describe_image("sha256:shop/api:1", &["shop/api:1"], 80_000_000),
                describe_image("sha256:0ld0ld0ld0ld", &[], 640_000_000),
                describe_image("sha256:tools", &["tools:2", "tools:latest"], 30_000_000),
            ],
            volumes: vec![
                describe_volume("shop_data"),
                describe_volume(ANONYMOUS_VOLUME),
            ],
            networks: vec![
                network("net-bridge", "bridge"),
                network("net-shop", "shop_default"),
            ],
            cache: vec![
                describe_record("old", "2024-03-01T10:20:30Z", 1_200_000_000),
                describe_record("new", &write_present_time(), 70_000_000),
            ],
        }
    }

    pub fn serve(&self) -> FakeEngine {
        let engine = FakeEngine::start("1.57");
        self.put_in(&engine);
        engine
    }

    pub fn serve_on_the_network(&self) -> FakeEngine {
        let engine = FakeEngine::start_on_the_network("1.57");
        self.put_in(&engine);
        engine
    }

    pub fn put_in(&self, engine: &FakeEngine) {
        engine.answer("/containers/json", json!(self.containers));
        for container in &self.containers {
            let id = read(container, "Id");
            engine.answer(&format!("/containers/{id}/json"), inspect(container));
            engine.reply(&format!("DELETE /containers/{id}"), Reply::Nothing(204));
        }
        let is_dangling = |image: &&Value| list_names(image, "RepoTags").is_empty();
        let dangling: Vec<&Value> = self.images.iter().filter(is_dangling).collect();
        engine.answer("/images/json?dangling", json!(dangling));
        engine.answer("/images/json", json!(self.images));
        for image in &self.images {
            let id = read(image, "Id");
            let mut names = list_names(image, "RepoTags");
            let mut digests = list_names(image, "RepoDigests");
            digests.retain(|digest| digest.contains('@'));
            let calls_a_digest_a_name = names.iter().any(|name| name.contains('@'));
            for digest in digests {
                if !calls_a_digest_a_name {
                    names.push(digest);
                } else if !names.contains(&digest) {
                    let unknown = json!({ "message": format!("{digest}: tag not known") });
                    let route = format!("DELETE /images/{digest}");
                    engine.reply(&route, Reply::Json(500, unknown));
                }
            }
            let found = json!({
                "Id": id,
                "RepoTags": image["RepoTags"],
                "RepoDigests": image["RepoDigests"]
            });
            for name in names.iter().copied().chain([id]) {
                engine.answer(&format!("/images/{name}/json"), found.clone());
                let is_the_last_name = names.last() == Some(&name) || names.is_empty();
                let removed = if name == id && names.len() > 1 {
                    Reply::Json(409, json!({ "message": MUST_BE_FORCED }))
                } else if is_the_last_name || name == id {
                    Reply::Json(200, json!([{ "Untagged": name }, { "Deleted": id }]))
                } else {
                    Reply::Json(200, json!([{ "Untagged": name }]))
                };
                engine.reply(&format!("DELETE /images/{name}"), removed);
            }
        }
        engine.answer("/volumes", json!({ "Volumes": self.volumes }));
        for volume in &self.volumes {
            let name = read(volume, "Name");
            engine.answer(&format!("/volumes/{name}"), volume.clone());
            engine.reply(&format!("DELETE /volumes/{name}"), Reply::Nothing(204));
        }
        engine.answer("/networks", json!(self.networks));
        for network in &self.networks {
            let route = format!("DELETE /networks/{}", read(network, "Id"));
            engine.reply(&route, Reply::Nothing(204));
        }
        let measure = |volume: &Value| {
            let mut measured = volume.clone();
            measured["UsageData"] = json!({ "Size": 5_000_000, "RefCount": 0 });
            measured
        };
        let measured: Vec<Value> = self.volumes.iter().map(measure).collect();
        engine.answer(
            "/system/df",
            json!({
                "VolumeUsage": { "TotalCount": measured.len(), "Items": measured },
                "BuildCacheUsage": { "TotalCount": self.cache.len(), "Items": self.cache }
            }),
        );
        let pruned = json!({ "CachesDeleted": ["old"], "SpaceReclaimed": 1_200_000_000 });
        engine.answer("POST /build/prune", pruned);
    }
}

fn list_names<'image>(image: &'image Value, field: &str) -> Vec<&'image str> {
    let names = image[field].as_array().into_iter().flatten();
    let names = names.filter_map(Value::as_str);
    names.filter(|name| !name.starts_with("<none>")).collect()
}

pub fn describe_container(id: &str, name: &str, state: &str, image: &str) -> Value {
    json!({
        "Id": id,
        "Names": [format!("/{name}")],
        "Image": image,
        "ImageID": format!("sha256:{image}"),
        "State": state,
        "Labels": { "com.docker.compose.project": "shop" },
        "Mounts": [{ "Type": "volume", "Name": "shop_data", "Destination": "/data" }],
        "NetworkSettings": { "Networks": { "shop_default": { "NetworkID": "net-shop" } } }
    })
}

pub fn describe_image(id: &str, tags: &[&str], bytes: u64) -> Value {
    json!({
        "Id": id, "ParentId": "", "RepoTags": tags, "RepoDigests": [],
        "Created": 1_700_000_000, "Size": bytes, "SharedSize": 0,
        "Labels": null, "Containers": -1
    })
}

fn describe_volume(name: &str) -> Value {
    json!({
        "Name": name, "Driver": "local", "Mountpoint": format!("/made/up/{name}"),
        "Labels": {}, "Scope": "local", "Options": null, "CreatedAt": LONG_AGO
    })
}

fn describe_record(id: &str, last_used: &str, bytes: u64) -> Value {
    json!({
        "ID": id, "Type": "regular", "InUse": false, "Shared": false, "Size": bytes,
        "CreatedAt": LONG_AGO, "LastUsedAt": last_used
    })
}

fn inspect(listed: &Value) -> Value {
    json!({
        "Id": listed["Id"],
        "Name": listed["Names"][0],
        "Image": listed["ImageID"],
        "SizeRw": 2_100_000,
        "State": {
            "Status": listed["State"], "StartedAt": LONG_AGO, "FinishedAt": LONG_AGO_TOO
        },
        "Config": { "Image": listed["Image"], "Labels": listed["Labels"] },
        "Mounts": listed["Mounts"],
        "NetworkSettings": listed["NetworkSettings"]
    })
}

fn read<'value>(object: &'value Value, field: &str) -> &'value str {
    object[field].as_str().unwrap_or_default()
}
