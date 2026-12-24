use serde_json::{Value, json};

use super::engine::Engine;
use super::images::Program::{EndsAtOnce, WaitsForever};
use super::images::{commit, import};

const FIRST_VERSION_THAT_MOUNTS_IMAGES: u32 = 48;

pub struct Workshop {
    pub date_of_the_volume: Value,
    pub running: String,
    pub image_that_runs: String,
    pub image_that_stopped: String,
    pub dangling: String,
    pub with_names: String,
    pub rebuilt: String,
    pub parent: String,
    pub child: String,
    pub mounted: Option<String>,
}

impl Workshop {
    pub fn build(engine: &Engine) -> Self {
        for name in ["kept-data", "running-data"] {
            create_volume(engine, name);
        }
        let date_of_the_volume = read_date(engine, "kept-data");
        create_network(engine, "only-stopped");
        let image_that_runs = import(engine, Some("runs:1"), WaitsForever, "runs");
        let image_that_stopped = import(engine, Some("stops:1"), EndsAtOnce, "stops");
        let running = start(
            engine,
            "running",
            &image_that_runs,
            &json!({ "NetworkMode": "none", "Binds": ["running-data:/data"] }),
        );
        run_until_it_ends(engine, "stopped", &image_that_stopped);
        let dangling = import(engine, None, EndsAtOnce, "dangling");
        let with_names = import(engine, Some("names:1"), EndsAtOnce, "names");
        engine.change("POST", "/images/names:1/tag?repo=names&tag=2", &[]);
        let rebuilt = rebuild(engine);
        let (parent, child) = derive(engine);
        Self {
            mounted: mount_an_image(engine, &image_that_runs),
            date_of_the_volume,
            running,
            image_that_runs,
            image_that_stopped,
            dangling,
            with_names,
            rebuilt,
            parent,
            child,
        }
    }
}

pub fn read_date(engine: &Engine, volume: &str) -> Value {
    let date = engine.read(&format!("/volumes/{volume}"))["CreatedAt"].clone();
    assert!(date.is_string(), "{date}");
    date
}

fn create_volume(engine: &Engine, name: &str) {
    let settings = json!({ "Name": name });
    engine.change("POST", "/volumes/create", settings.to_string().as_bytes());
}

fn create_network(engine: &Engine, name: &str) {
    let settings = json!({ "Name": name, "Driver": "bridge" });
    engine.change("POST", "/networks/create", settings.to_string().as_bytes());
}

pub fn run_until_it_ends(engine: &Engine, name: &str, image: &str) {
    let host = json!({ "NetworkMode": "only-stopped", "Binds": ["kept-data:/data"] });
    start(engine, name, image, &host);
    engine.change("POST", &format!("/containers/{name}/wait"), &[]);
}

fn start(engine: &Engine, name: &str, image: &str, host: &Value) -> String {
    let id = create(engine, name, image, host);
    engine.change("POST", &format!("/containers/{id}/start"), &[]);
    id
}

fn create(engine: &Engine, name: &str, image: &str, host: &Value) -> String {
    let settings = json!({ "Image": image, "Cmd": ["/program"], "HostConfig": host });
    let path = format!("/containers/create?name={name}");
    let created = engine.change("POST", &path, settings.to_string().as_bytes());
    created.read_json()["Id"].as_str().unwrap().into()
}

fn rebuild(engine: &Engine) -> String {
    let first = import(engine, Some("rebuilt:1"), WaitsForever, "first version");
    let host = json!({ "NetworkMode": "none" });
    let user = start(engine, "uses-the-first-version", &first, &host);
    commit(engine, &user, Some("built-on-it:1"));
    import(engine, Some("rebuilt:1"), WaitsForever, "second version");
    first
}

fn derive(engine: &Engine) -> (String, String) {
    let parent = import(engine, None, EndsAtOnce, "parent");
    let host = json!({ "NetworkMode": "none" });
    let container = create(engine, "makes-the-child", &parent, &host);
    let child = commit(engine, &container, None);
    engine.change("DELETE", &format!("/containers/{container}"), &[]);
    (parent, child)
}

fn mount_an_image(engine: &Engine, image_that_runs: &str) -> Option<String> {
    if engine.is_docker() && engine.minor_version < FIRST_VERSION_THAT_MOUNTS_IMAGES {
        println!("This version cannot mount an image in a container");
        return None;
    }
    let mounted = import(engine, None, EndsAtOnce, "mounted");
    if engine.is_docker() {
        let mount = json!({ "Type": "image", "Source": mounted, "Target": "/mounted" });
        let host = json!({ "NetworkMode": "none", "Mounts": [mount] });
        start(engine, "mounts-an-image", image_that_runs, &host);
    } else {
        start_podman_container_with_an_image(engine, image_that_runs, &mounted);
    }
    Some(mounted)
}

fn start_podman_container_with_an_image(engine: &Engine, image: &str, mounted: &str) {
    let without_prefix = |id: &str| id.trim_start_matches("sha256:").to_string();
    let settings = json!({
        "name": "mounts-an-image",
        "image": without_prefix(image),
        "command": ["/program"],
        "netns": { "nsmode": "none" },
        "image_volumes": [{
            "Source": without_prefix(mounted),
            "Destination": "/mounted",
            "ReadWrite": false
        }]
    });
    let settings = settings.to_string();
    let created = engine.ask_podman("POST", "/containers/create", settings.as_bytes());
    assert!(created.is_success(), "{}", created.text);
    engine.change("POST", "/containers/mounts-an-image/start", &[]);
}
