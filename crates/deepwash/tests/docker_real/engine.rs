use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

const LONGEST_ANSWER: Duration = Duration::from_secs(120);
const NEWEST_VERSION_OF_THESE_REQUESTS: u32 = 51;
const SHOWN_CHARACTERS: usize = 1_500;
const PODMAN: &str = "Podman Engine";

pub struct Engine {
    pub socket: PathBuf,
    pub minor_version: u32,
    pub podman_version: Option<u32>,
}

pub struct Answer {
    pub status: u16,
    pub text: String,
}

impl Answer {
    pub fn read_json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|error| panic!("{error}: {}", self.text))
    }

    pub fn expect_success(self, asked: &str) -> Result<Self, String> {
        if self.is_success() {
            return Ok(self);
        }
        Err(format!("{asked}: {} {}", self.status, self.text.trim_end()))
    }

    fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

impl Engine {
    pub fn open(socket: &Path) -> Self {
        let version = send(socket, "GET", "/version", &[]);
        assert!(version.is_success(), "the engine does not give its version");
        let version = version.read_json();
        let interface = version["ApiVersion"].as_str().unwrap();
        let minor = interface.strip_prefix("1.").unwrap().parse().unwrap();
        let mut parts = version["Components"].as_array().into_iter().flatten();
        let podman = parts.find(|part| part["Name"] == PODMAN);
        Self {
            socket: socket.into(),
            minor_version: minor,
            podman_version: podman.map(|part| {
                let version = part["Version"].as_str().unwrap();
                version.split('.').next().unwrap().parse().unwrap()
            }),
        }
    }

    pub fn is_docker(&self) -> bool {
        self.podman_version.is_none()
    }

    pub fn describe(&self) -> String {
        match self.podman_version {
            Some(version) => format!("Podman {version}"),
            None => format!("Docker with API 1.{}", self.minor_version),
        }
    }

    pub fn write_host(&self) -> String {
        format!("unix://{}", self.socket.display())
    }

    pub fn ask(&self, method: &str, path: &str, body: &[u8]) -> Answer {
        let version = self.minor_version.min(NEWEST_VERSION_OF_THESE_REQUESTS);
        send(&self.socket, method, &format!("/v1.{version}{path}"), body)
    }

    pub fn ask_podman(&self, method: &str, path: &str, body: &[u8]) -> Answer {
        send(&self.socket, method, &format!("/v4.0.0/libpod{path}"), body)
    }

    pub fn read(&self, path: &str) -> Value {
        let answer = self.ask("GET", path, &[]);
        assert!(answer.is_success(), "GET {path}: {}", answer.text);
        answer.read_json()
    }

    pub fn change(&self, method: &str, path: &str, body: &[u8]) -> Result<Answer, String> {
        let answer = self.ask(method, path, body);
        answer.expect_success(&format!("{method} {path}"))
    }

    pub fn has(&self, path: &str) -> bool {
        let answer = self.ask("GET", path, &[]);
        match answer.status {
            200 => true,
            404 => false,
            status => panic!("GET {path}: {status} {}", answer.text),
        }
    }

    pub fn has_image(&self, id: &str) -> bool {
        self.list_images(true).contains(id)
    }

    pub fn list_images(&self, with_hidden_ones: bool) -> BTreeSet<String> {
        let images = self.read(&format!("/images/json?all={with_hidden_ones}"));
        read_each(&images, "Id")
    }

    pub fn list_containers(&self) -> BTreeSet<String> {
        read_each(&self.read("/containers/json?all=true"), "Id")
    }

    pub fn list_volumes(&self) -> BTreeSet<String> {
        read_each(&self.read("/volumes")["Volumes"], "Name")
    }

    pub fn list_networks(&self) -> BTreeSet<String> {
        read_each(&self.read("/networks"), "Name")
    }

    pub fn list_cache_records(&self) -> Vec<Value> {
        let usage = self.read("/system/df?type=build-cache");
        usage["BuildCache"].as_array().cloned().unwrap_or_default()
    }

    pub fn list_everything(&self) -> [BTreeSet<String>; 4] {
        [
            self.list_containers(),
            self.list_images(true),
            self.list_volumes(),
            self.list_networks(),
        ]
    }
}

fn read_each(list: &Value, field: &str) -> BTreeSet<String> {
    let entries = list.as_array().into_iter().flatten();
    let texts = entries.map(|entry| entry[field].as_str().unwrap().to_string());
    texts.collect()
}

fn send(socket: &Path, method: &str, path: &str, body: &[u8]) -> Answer {
    println!("> {method} {path}{}", describe_body(body));
    let mut connection = UnixStream::connect(socket).unwrap();
    connection.set_read_timeout(Some(LONGEST_ANSWER)).unwrap();
    let kind = if body.starts_with(b"{") {
        "application/json"
    } else {
        "application/x-tar"
    };
    let head = format!(
        "{method} {path} HTTP/1.0\r\nHost: engine\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    connection.write_all(head.as_bytes()).unwrap();
    connection.write_all(body).unwrap();
    let mut bytes = Vec::new();
    connection.read_to_end(&mut bytes).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    let (head, text) = text.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    println!("< {status} {}", shorten(text));
    Answer {
        status,
        text: text.into(),
    }
}

fn describe_body(body: &[u8]) -> String {
    if body.is_empty() {
        String::new()
    } else if body.starts_with(b"{") {
        format!(" {}", String::from_utf8_lossy(body))
    } else {
        format!(" ({} bytes)", body.len())
    }
}

fn shorten(text: &str) -> String {
    let text = text.trim_end();
    let mut shown: String = text.chars().take(SHOWN_CHARACTERS).collect();
    if shown.len() < text.len() {
        shown.push_str(" ...");
    }
    shown
}
