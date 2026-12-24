use std::net::TcpListener;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::{Reply, Shared};

const REMOVED: &str = "DELETE /containers/";
const END_OF_REQUEST: &[u8] = b"\r\n\r\n";
const FOREVER: Duration = Duration::from_secs(3_600);
const PAUSE_OF_A_SLOW_ANSWER: Duration = Duration::from_millis(30);

pub enum Place {
    OnThisComputer(String),
    OnTheNetwork(TcpListener),
}

pub async fn serve(place: Place, shared: Arc<Shared>, ready: mpsc::Sender<()>) {
    match place {
        Place::OnThisComputer(path) => serve_locally(path, shared, ready).await,
        Place::OnTheNetwork(listener) => serve_on_the_network(listener, shared, ready).await,
    }
}

async fn serve_on_the_network(listener: TcpListener, shared: Arc<Shared>, ready: mpsc::Sender<()>) {
    listener.set_nonblocking(true).unwrap();
    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
    ready.send(()).unwrap();
    while let Ok((connection, _)) = listener.accept().await {
        tokio::spawn(answer_one_request(connection, Arc::clone(&shared)));
    }
}

#[cfg(unix)]
async fn serve_locally(path: String, shared: Arc<Shared>, ready: mpsc::Sender<()>) {
    let listener = tokio::net::UnixListener::bind(path).unwrap();
    ready.send(()).unwrap();
    while let Ok((connection, _)) = listener.accept().await {
        tokio::spawn(answer_one_request(connection, Arc::clone(&shared)));
    }
}

#[cfg(windows)]
async fn serve_locally(path: String, shared: Arc<Shared>, ready: mpsc::Sender<()>) {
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
    if !["GET", "HEAD"].contains(&method.as_str()) {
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
    let reply = match reply {
        Some(Reply::Late(delay, late_reply)) => {
            tokio::time::sleep(delay).await;
            Some(*late_reply)
        }
        other => other,
    };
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
        Reply::Late(..) | Reply::Never => tokio::time::sleep(FOREVER).await,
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
