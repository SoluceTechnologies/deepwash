use std::collections::{HashMap, VecDeque};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::oneshot;

use crate::clock::write_present_time;
use serving::{Place, serve};

mod serving;

const IDENTIFIER: &str = "made-up-identifier";

#[derive(Debug, Clone)]
pub enum Reply {
    Json(u16, Value),
    Text(String),
    Nothing(u16),
    HangsUp,
    CutInTheMiddle,
    StopsAfterHeaders,
    Never,
    Late(Duration, Box<Reply>),
}

#[derive(Default)]
struct Shared {
    first_replies: Mutex<HashMap<String, VecDeque<Reply>>>,
    replies: Mutex<HashMap<String, Reply>>,
    requests: Mutex<Vec<String>>,
    changes: Mutex<Vec<String>>,
    running_inspections: AtomicUsize,
    most_inspections: AtomicUsize,
}

impl Shared {
    fn choose_reply(&self, route: &str) -> Option<Reply> {
        let mut first_replies = self.first_replies.lock().unwrap();
        let waiting = first_replies.get_mut(route).and_then(VecDeque::pop_front);
        let replies = self.replies.lock().unwrap();
        let (plain, _) = route.split_once('?').unwrap_or((route, ""));
        let known = replies.get(route).or_else(|| replies.get(plain));
        waiting.or_else(|| known.cloned())
    }

    fn forget_container(&self, id: &str) {
        let mut replies = self.replies.lock().unwrap();
        replies.remove(&format!("/containers/{id}/json"));
        if let Some(Reply::Json(_, Value::Array(listed))) = replies.get_mut("/containers/json") {
            listed.retain(|container| container["Id"] != id);
        }
    }
}

pub struct FakeEngine {
    pub host: String,
    shared: Arc<Shared>,
    stop: Option<oneshot::Sender<()>>,
    server: Option<JoinHandle<()>>,
    _folder: TempDir,
}

impl FakeEngine {
    pub fn start(api_version: &str) -> Self {
        let folder = TempDir::new().unwrap();
        let path = choose_path(&folder);
        let host = make_host(&path);
        Self::start_at(Place::OnThisComputer(path), host, folder, api_version)
    }

    pub fn start_on_the_network(api_version: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = format!("tcp://{}", listener.local_addr().unwrap());
        let folder = TempDir::new().unwrap();
        Self::start_at(Place::OnTheNetwork(listener), host, folder, api_version)
    }

    fn start_at(place: Place, host: String, folder: TempDir, api_version: &str) -> Self {
        let shared = Arc::new(Shared::default());
        let (stop, stopped) = oneshot::channel();
        let (ready, is_ready) = mpsc::channel();
        let served = Arc::clone(&shared);
        let server = thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let serving = tokio::spawn(serve(place, served, ready));
                let _ = stopped.await;
                serving.abort();
            });
        });
        is_ready.recv().unwrap();
        let engine = Self {
            host,
            shared,
            stop: Some(stop),
            server: Some(server),
            _folder: folder,
        };
        engine.describe_empty_docker(api_version);
        engine
    }

    pub fn describe_version(&self, api_version: &str) {
        self.answer(
            "/version",
            json!({
                "ApiVersion": api_version,
                "Version": "1.0",
                "Components": [{ "Name": "Engine", "Version": "1.0" }]
            }),
        );
    }

    fn describe_empty_docker(&self, api_version: &str) {
        self.describe_version(api_version);
        self.tell_time(&write_present_time());
        self.answer("/images/json", json!([]));
        self.answer("/images/json?dangling", json!([]));
        self.answer("/volumes", json!({ "Volumes": [], "Warnings": null }));
        self.answer("/networks", json!([]));
        self.answer("/containers/json", json!([]));
        self.answer(
            "/system/df",
            json!({ "VolumeUsage": {}, "BuildCacheUsage": {} }),
        );
    }

    pub fn identify(&self, identifier: &str) {
        self.describe_computer(identifier, "/made/up/storage", &write_present_time());
    }

    pub fn store_in(&self, folder: &str) {
        self.describe_computer(IDENTIFIER, folder, &write_present_time());
    }

    pub fn tell_time(&self, written: &str) {
        self.describe_computer(IDENTIFIER, "/made/up/storage", written);
    }

    fn describe_computer(&self, identifier: &str, folder: &str, time: &str) {
        self.answer(
            "/info",
            json!({
                "ID": identifier, "Name": "made-up-computer",
                "DockerRootDir": folder, "SystemTime": time
            }),
        );
    }

    pub fn answer(&self, path: &str, content: Value) {
        self.reply(path, Reply::Json(200, content));
    }

    pub fn reply(&self, path: &str, reply: Reply) {
        let mut replies = self.shared.replies.lock().unwrap();
        replies.insert(path.into(), reply);
    }

    pub fn answer_once(&self, path: &str, content: Value) {
        let mut replies = self.shared.first_replies.lock().unwrap();
        let waiting = replies.entry(path.into()).or_default();
        waiting.push_back(Reply::Json(200, content));
    }

    pub fn list_requests(&self) -> Vec<String> {
        self.shared.requests.lock().unwrap().clone()
    }

    pub fn list_changes(&self) -> Vec<String> {
        self.shared.changes.lock().unwrap().clone()
    }

    pub fn count_most_inspections(&self) -> usize {
        self.shared.most_inspections.load(Ordering::SeqCst)
    }
}

impl FakeEngine {
    pub fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(server) = self.server.take() {
            let _ = server.join();
            wait_until_programs_being_started_let_go(&self.host);
        }
    }
}

impl Drop for FakeEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(unix)]
fn wait_until_programs_being_started_let_go(host: &str) {
    use std::os::unix::net::UnixStream;

    let path = host.trim_start_matches("unix://");
    while UnixStream::connect(path).is_ok() {
        thread::yield_now();
    }
}

#[cfg(windows)]
fn wait_until_programs_being_started_let_go(_host: &str) {}

#[cfg(unix)]
fn choose_path(folder: &TempDir) -> String {
    folder.path().join("e").to_str().unwrap().into()
}

#[cfg(windows)]
fn choose_path(folder: &TempDir) -> String {
    let unique = folder.path().file_name().unwrap().to_str().unwrap();
    format!("//./pipe/deepwash-test-{unique}")
}

fn make_host(path: &str) -> String {
    let scheme = if cfg!(windows) { "npipe" } else { "unix" };
    format!("{scheme}://{path}")
}
