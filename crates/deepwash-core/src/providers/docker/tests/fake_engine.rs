use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::oneshot;

const REMOVED: &str = "DELETE /containers/";
const END_OF_REQUEST: &[u8] = b"\r\n\r\n";
const FOREVER: Duration = Duration::from_secs(3_600);
const PAUSE_OF_A_SLOW_ANSWER: Duration = Duration::from_millis(30);

#[derive(Debug, Clone)]
pub enum Reply {
    Json(u16, Value),
    Text(String),
    Nothing(u16),
    HangsUp,
    CutInTheMiddle,
    StopsAfterHeaders,
    Never,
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
        let shared = Arc::new(Shared::default());
        let (stop, stopped) = oneshot::channel();
        let (ready, is_ready) = mpsc::channel();
        let (path, served) = (choose_path(&folder), Arc::clone(&shared));
        let host = make_host(&path);
        let server = thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let serving = tokio::spawn(serve(path, served, ready));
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

    fn describe_empty_docker(&self, api_version: &str) {
        self.answer(
            "/version",
            json!({
                "ApiVersion": api_version,
                "Version": "1.0",
                "Components": [{ "Name": "Engine", "Version": "1.0" }]
            }),
        );
        self.answer("/info", json!({ "ID": "made-up-identifier" }));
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
        }
    }
}

impl Drop for FakeEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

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

#[cfg(unix)]
async fn serve(path: String, shared: Arc<Shared>, ready: mpsc::Sender<()>) {
    let listener = tokio::net::UnixListener::bind(path).unwrap();
    ready.send(()).unwrap();
    while let Ok((connection, _)) = listener.accept().await {
        tokio::spawn(answer_one_request(connection, Arc::clone(&shared)));
    }
}

#[cfg(windows)]
async fn serve(path: String, shared: Arc<Shared>, ready: mpsc::Sender<()>) {
    use tokio::net::windows::named_pipe::ServerOptions;

    let mut waiting = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&path)
        .unwrap();
    ready.send(()).unwrap();
    while waiting.connect().await.is_ok() {
        let next = ServerOptions::new().create(&path).unwrap();
        let connection = std::mem::replace(&mut waiting, next);
        tokio::spawn(answer_one_request(connection, Arc::clone(&shared)));
    }
}

async fn answer_one_request(
    mut connection: impl AsyncRead + AsyncWrite + Unpin,
    shared: Arc<Shared>,
) {
    let Some((method, target)) = read_target(&mut connection).await else {
        return;
    };
    let mut route = find_route(&target);
    if method != "GET" {
        let mut changes = shared.changes.lock().unwrap();
        changes.push(format!("{method} {target}"));
        route = format!("{method} {route}");
    }
    shared.requests.lock().unwrap().push(target);
    let is_inspection = route.starts_with("/containers/") && route != "/containers/json";
    if is_inspection {
        let running = shared.running_inspections.fetch_add(1, Ordering::SeqCst) + 1;
        shared.most_inspections.fetch_max(running, Ordering::SeqCst);
        tokio::time::sleep(PAUSE_OF_A_SLOW_ANSWER).await;
        shared.running_inspections.fetch_sub(1, Ordering::SeqCst);
    }
    let reply = shared.choose_reply(&route);
    if let (Some(id), Some(Reply::Nothing(204))) = (route.strip_prefix(REMOVED), &reply) {
        shared.forget_container(id);
    }
    let missing = Reply::Json(404, json!({ "message": format!("no answer for {route}") }));
    write_reply(&mut connection, reply.unwrap_or(missing)).await;
    let _ = connection.shutdown().await;
}

async fn read_target(connection: &mut (impl AsyncRead + Unpin)) -> Option<(String, String)> {
    let mut request = Vec::new();
    while !request.ends_with(END_OF_REQUEST) {
        request.push(connection.read_u8().await.ok()?);
    }
    let request = String::from_utf8(request).ok()?;
    let (method, rest) = request.split_once(' ')?;
    let (target, _) = rest.split_once(' ')?;
    Some((method.into(), target.into()))
}

fn find_route(target: &str) -> String {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let unversioned = path
        .strip_prefix("/v1.")
        .and_then(|rest| rest.split_once('/'))
        .map_or(path.to_string(), |(_, route)| format!("/{route}"));
    let question = if query.contains("size=true") && unversioned.starts_with("/containers/") {
        "?size"
    } else if query.contains("dangling") {
        "?dangling"
    } else if query.contains("all=true") && unversioned.starts_with("/images/") {
        "?all"
    } else {
        ""
    };
    format!("{unversioned}{question}")
}

async fn write_reply(connection: &mut (impl AsyncWrite + Unpin), reply: Reply) {
    match reply {
        Reply::Json(status, content) => write_text(connection, status, &content.to_string()).await,
        Reply::Text(content) => write_text(connection, 200, &content).await,
        Reply::Nothing(status) => write_text(connection, status, "").await,
        Reply::HangsUp => {}
        Reply::CutInTheMiddle => write_head(connection, 200, 1_000, "[{\"Id\":").await,
        Reply::StopsAfterHeaders => {
            write_head(connection, 200, 1_000, "[").await;
            tokio::time::sleep(FOREVER).await;
        }
        Reply::Never => tokio::time::sleep(FOREVER).await,
    }
}

async fn write_text(connection: &mut (impl AsyncWrite + Unpin), status: u16, content: &str) {
    write_head(connection, status, content.len(), content).await;
}

async fn write_head(
    connection: &mut (impl AsyncWrite + Unpin),
    status: u16,
    announced_length: usize,
    content: &str,
) {
    let answer = format!(
        "HTTP/1.1 {status} Made up\r\nContent-Type: application/json\r\n\
         Content-Length: {announced_length}\r\nConnection: close\r\n\r\n{content}"
    );
    let _ = connection.write_all(answer.as_bytes()).await;
    let _ = connection.flush().await;
}
