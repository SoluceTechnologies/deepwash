use serde_json::{Value, json};

use super::engine::Engine;
use super::images::Program::{EndsAtOnce, WaitsForever};
use super::images::{commit, import};
use super::unable::Unable;

const FIRST_VERSION_THAT_MOUNTS_IMAGES: u32 = 48;

type Made<Thing> = Result<Thing, String>;

pub struct Workshop {
    pub date_of_the_volume: Value,
    pub running: String,
    pub image_that_runs: String,
    pub image_that_stopped: String,
    pub with_names: String,
    pub dangling: Option<String>,
    pub rebuilt: Option<String>,
    pub family: Option<Family>,
    pub mounted: Option<String>,
}

pub struct Family {
    pub parent: String,
    pub child: String,
}

impl Workshop {
    pub fn build(engine: &Engine, unable: &mut Unable) -> Made<Self> {
        for name in ["kept-data", "running-data"] {
            let settings = json!({ "Name": name }).to_string();
            engine.change("POST", "/volumes/create", settings.as_bytes())?;
        }
        let date_of_the_volume = read_date(engine, "kept-data");
        let network = json!({ "Name": "only-stopped", "Driver": "bridge" }).to_string();
        engine.change("POST", "/networks/create", network.as_bytes())?;
        let image_that_runs = import(engine, Some("runs:1"), WaitsForever, "runs")?;
        let image_that_stopped = import(engine, Some("stops:1"), EndsAtOnce, "stops")?;
        let volume = json!({ "NetworkMode": "none", "Binds": ["running-data:/data"] });
        let running = start(engine, "running", &image_that_runs, &volume)?;
        run_until_it_ends(engine, "stopped", &image_that_stopped)?;
        let with_names = import(engine, Some("names:1"), EndsAtOnce, "names")?;
        engine.change("POST", "/images/names:1/tag?repo=names&tag=2", &[])?;
        let dangling = import(engine, None, EndsAtOnce, "dangling");
        let mounted = if can_mount_an_image(engine) {
            let mounted = mount_an_image(engine, &image_that_runs);
            unable.note("mount an image without a name in a container", mounted)
        } else {
            None
        };
        Ok(Self {
            date_of_the_volume,
            running,
            image_that_runs,
            image_that_stopped,
            with_names,
            dangling: unable.note("import an image without a name", dangling),
            rebuilt: unable.note("build on an image that is then rebuilt", rebuild(engine)),
            family: unable.note("build an image without a name on another", derive(engine)),
            mounted,
        })
    }
}

pub fn read_date(engine: &Engine, volume: &str) -> Value {
    let date = engine.read(&format!("/volumes/{volume}"))["CreatedAt"].clone();
    assert!(date.is_string(), "{date}");
    date
}

pub fn run_until_it_ends(engine: &Engine, name: &str, image: &str) -> Made<()> {
    let host = json!({ "NetworkMode": "only-stopped", "Binds": ["kept-data:/data"] });
    start(engine, name, image, &host)?;
    engine.change("POST", &format!("/containers/{name}/wait"), &[])?;
    Ok(())
}

fn start(engine: &Engine, name: &str, image: &str, host: &Value) -> Made<String> {
    let id = create(engine, name, image, host)?;
    engine.change("POST", &format!("/containers/{id}/start"), &[])?;
    Ok(id)
}

fn create(engine: &Engine, name: &str, image: &str, host: &Value) -> Made<String> {
    let mut host = host.clone();
    if !engine.is_docker() {
        host["SecurityOpt"] = json!(["apparmor=unconfined"]);
    }
    let settings = json!({ "Image": image, "Cmd": ["/program"], "HostConfig": host });
    let path = format!("/containers/create?name={name}");
    let created = engine.change("POST", &path, settings.to_string().as_bytes())?;
    Ok(created.read_json()["Id"].as_str().unwrap().into())
}

fn rebuild(engine: &Engine) -> Made<String> {
    let first = import(engine, Some("rebuilt:1"), WaitsForever, "first version")?;
    let host = json!({ "NetworkMode": "none" });
    let user = start(engine, "uses-the-first-version", &first, &host)?;
    commit(engine, &user, Some("built-on-it:1"))?;
    import(engine, Some("rebuilt:1"), WaitsForever, "second version")?;
    Ok(first)
}

fn derive(engine: &Engine) -> Made<Family> {
    let parent = import(engine, None, EndsAtOnce, "parent")?;
    let host = json!({ "NetworkMode": "none" });
    let container = create(engine, "makes-the-child", &parent, &host)?;
    let child = commit(engine, &container, None)?;
    engine.change("DELETE", &format!("/containers/{container}"), &[])?;
    Ok(Family { parent, child })
}

fn can_mount_an_image(engine: &Engine) -> bool {
    let can_mount = !engine.is_docker() || engine.minor_version >= FIRST_VERSION_THAT_MOUNTS_IMAGES;
    if !can_mount {
        println!(
            "NOT CHECKED: {} cannot mount an image in a container",
            engine.describe()
        );
    }
    can_mount
}

fn mount_an_image(engine: &Engine, image_that_runs: &str) -> Made<String> {
    let mounted = import(engine, None, EndsAtOnce, "mounted")?;
    if engine.is_docker() {
        let mount = json!({ "Type": "image", "Source": mounted, "Target": "/mounted" });
        let host = json!({ "NetworkMode": "none", "Mounts": [mount] });
        start(engine, "mounts-an-image", image_that_runs, &host)?;
    } else {
        start_podman_container_with_an_image(engine, image_that_runs, &mounted)?;
    }
    Ok(mounted)
}

fn start_podman_container_with_an_image(engine: &Engine, image: &str, mounted: &str) -> Made<()> {
    let without_prefix = |id: &str| id.trim_start_matches("sha256:").to_string();
    let settings = json!({
        "name": "mounts-an-image",
        "image": without_prefix(image),
        "command": ["/program"],
        "apparmor_profile": "unconfined",
        "netns": { "nsmode": "none" },
        "image_volumes": [{
            "Source": without_prefix(mounted),
            "Destination": "/mounted",
            "ReadWrite": false
        }]
    });
    let path = "/containers/create";
    let created = engine.ask_podman("POST", path, settings.to_string().as_bytes());
    created.expect_success(path)?;
    engine.change("POST", "/containers/mounts-an-image/start", &[])?;
    Ok(())
}
