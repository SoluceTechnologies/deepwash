use assert_cmd::Command;
use serde_json::json;

use super::deepwash::Deepwash;
use super::engine::Engine;
use super::images::Program::EndsAtOnce;
use super::images::{archive_entries, archive_files, find_new_image};
use super::unable::Unable;

const STORE_OF_CONTAINERD: &str = "io.containerd.snapshotter";
const REPOSITORIES: [&str; 2] = ["docker.io/library/first", "example.invalid/second"];
const SHOWN_REPOSITORIES: [&str; 2] = ["first@sha256:", "example.invalid/second@sha256:"];

struct Blob {
    digest: String,
    content: Vec<u8>,
}

impl Blob {
    fn new(content: Vec<u8>) -> Self {
        let mut program = Command::new("sha256sum");
        let output = program.write_stdin(content.clone()).output().unwrap();
        let written = String::from_utf8(output.stdout).unwrap();
        let sum = written.split(' ').next().unwrap();
        assert_eq!(sum.len(), 64, "{written}");
        Self {
            digest: format!("sha256:{sum}"),
            content,
        }
    }

    fn describe(&self, kind: &str) -> serde_json::Value {
        json!({
            "mediaType": format!("application/vnd.oci.image.{kind}"),
            "digest": self.digest,
            "size": self.content.len()
        })
    }

    fn locate(&self) -> String {
        format!("blobs/{}", self.digest.replace(':', "/"))
    }
}

pub fn check(engine: &Engine, deepwash: &Deepwash, unable: &mut Unable) {
    if !engine.read("/info")["DriverStatus"]
        .to_string()
        .contains(STORE_OF_CONTAINERD)
    {
        println!(
            "NOT CHECKED: {} gives a digest only to an image that comes from a registry",
            engine.describe()
        );
        return;
    }
    let archive = archive_image_of_two_repositories();
    let loaded = find_new_image(engine, || engine.change("POST", "/images/load", &archive));
    let Some(image) = unable.note("load an image with two digests", loaded) else {
        return;
    };
    let listed = deepwash.list(&[]);
    let row = listed.find("image", &image);
    assert_eq!(row["ticked"], false, "{row}");
    assert_eq!(row["risk"], "costly", "{row}");
    for repository in SHOWN_REPOSITORIES {
        let details = row["details"].to_string();
        assert!(details.contains(repository), "{details}");
    }
    let chosen = listed.identify("image", &image);
    deepwash.remove(&["--select", chosen]).assert_success();
    assert!(!engine.has_image(&image));
}

fn archive_image_of_two_repositories() -> Vec<u8> {
    let layer = Blob::new(archive_files(EndsAtOnce, "two repositories"));
    let config = Blob::new(
        json!({
            "architecture": "amd64",
            "os": "linux",
            "config": {},
            "rootfs": { "type": "layers", "diff_ids": [layer.digest] }
        })
        .to_string()
        .into(),
    );
    let manifest = Blob::new(
        json!({
            "schemaVersion": 2,
            "mediaType": "application/vnd.oci.image.manifest.v1+json",
            "config": config.describe("config.v1+json"),
            "layers": [layer.describe("layer.v1.tar")]
        })
        .to_string()
        .into(),
    );
    let named = REPOSITORIES.map(|repository| {
        let mut described = manifest.describe("manifest.v1+json");
        let name = format!("{repository}@{}", manifest.digest);
        described["annotations"] = json!({ "io.containerd.image.name": name });
        described
    });
    let index = json!({ "schemaVersion": 2, "manifests": named }).to_string();
    let layout = json!({ "imageLayoutVersion": "1.0.0" }).to_string();
    let blobs = [&layer, &config, &manifest];
    let mut entries = vec![
        ("oci-layout".to_string(), layout.into_bytes()),
        ("index.json".to_string(), index.into_bytes()),
    ];
    entries.extend(blobs.map(|blob| (blob.locate(), blob.content.clone())));
    archive_entries(&entries)
}

#[test]
fn the_archive_names_one_image_in_two_repositories() {
    let folder = tempfile::TempDir::new().unwrap();
    let archive = folder.path().join("image.tar");
    std::fs::write(&archive, archive_image_of_two_repositories()).unwrap();
    let mut extraction = Command::new("tar");
    extraction
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(folder.path());
    extraction.assert().success().stderr("");
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(folder.path().join(name)).unwrap()).unwrap()
    };
    let index = read("index.json");
    let digests = [0, 1].map(|position| index["manifests"][position]["digest"].clone());
    assert_eq!(digests[0], digests[1]);
    let digest = digests[0].as_str().unwrap();
    let manifest = read(&format!("blobs/{}", digest.replace(':', "/")));
    let layer = manifest["layers"][0]["digest"].as_str().unwrap();
    let layer = folder.path().join("blobs").join(layer.replace(':', "/"));
    let size = manifest["layers"][0]["size"].as_u64().unwrap();
    assert_eq!(std::fs::metadata(layer).unwrap().len(), size);
}
