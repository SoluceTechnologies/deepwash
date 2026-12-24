use std::io::{Read, Write};
use std::net::TcpListener;

use serde_json::json;

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{Machine, connect, find_endpoint, make_host};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{Engine, EngineKind};

fn fail_to_connect(host: &str) -> EngineError {
    match Engine::connect(&find_endpoint(host), &CancelToken::new()) {
        Ok(_) => panic!("{host} answered"),
        Err(error) => error,
    }
}

#[test]
fn stopped_engine_is_not_running() {
    let machine = Machine::new();
    let missing = machine.folder.path().join("missing.sock");
    let error = fail_to_connect(&make_host(&missing));
    assert!(matches!(error, EngineError::NotRunning { .. }), "{error}");
    assert!(error.to_string().contains("Start"), "{error}");
}

#[cfg(unix)]
#[test]
fn a_socket_that_nobody_serves_is_not_running() {
    let machine = Machine::new();
    let socket = machine.folder.path().join("left.sock");
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());
    assert!(socket.exists());
    let error = fail_to_connect(&make_host(&socket));
    assert!(matches!(error, EngineError::NotRunning { .. }), "{error}");
}

#[cfg(unix)]
#[test]
fn refused_socket_is_permission_denied() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::safety::tests::fixtures::report_not_run;

    if rustix::process::geteuid().is_root() {
        return report_not_run("root may open every socket");
    }
    let machine = Machine::new();
    let folder = machine.folder.path().join("closed");
    std::fs::create_dir(&folder).unwrap();
    let socket = folder.join("s");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    set_permissions(&socket, Permissions::from_mode(0o000)).unwrap();
    let closed_socket = fail_to_connect(&make_host(&socket));
    set_permissions(&folder, Permissions::from_mode(0o000)).unwrap();
    let closed_folder = fail_to_connect(&make_host(&socket));
    set_permissions(&folder, Permissions::from_mode(0o700)).unwrap();
    for error in [closed_socket, closed_folder] {
        assert!(
            matches!(error, EngineError::PermissionDenied { .. }),
            "{error}"
        );
        assert!(error.to_string().contains("rootless"), "{error}");
    }
}

#[cfg(unix)]
#[test]
fn an_address_of_another_system_is_not_supported() {
    let error = fail_to_connect("npipe:////./pipe/made-up");
    assert!(matches!(error, EngineError::Unsupported { .. }), "{error}");
}

#[test]
fn a_named_tcp_engine_that_is_stopped_is_not_running() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("tcp://{}", listener.local_addr().unwrap());
    drop(listener);
    let error = fail_to_connect(&host);
    assert!(matches!(error, EngineError::NotRunning { .. }), "{error}");
}

#[test]
fn the_answer_of_the_engine_decides_its_kind() {
    let server = FakeEngine::start("1.41");
    assert_eq!(find_endpoint(&server.host).kind, EngineKind::Docker);
    assert_eq!(
        connect(&server).unwrap().endpoint().kind,
        EngineKind::Docker
    );
    server.answer(
        "/version",
        json!({ "ApiVersion": "1.41", "Components": [{ "Name": "Podman Engine", "Version": "5" }] }),
    );
    assert_eq!(
        connect(&server).unwrap().endpoint().kind,
        EngineKind::Podman
    );
}

#[test]
fn an_engine_that_does_not_say_its_version_is_refused() {
    for answer in [
        Reply::Text("<html>hello</html>".into()),
        Reply::Json(200, json!({ "Version": "1.0" })),
        Reply::Json(200, json!({ "ApiVersion": "new" })),
    ] {
        let server = FakeEngine::start("1.57");
        server.reply("/version", answer.clone());
        let error = connect(&server).err().unwrap();
        assert!(
            matches!(error, EngineError::UnexpectedAnswer { .. }),
            "{answer:?}: {error}"
        );
    }
}

#[test]
fn a_connection_that_is_cut_is_not_taken_for_an_answer() {
    for reply in [Reply::HangsUp, Reply::CutInTheMiddle] {
        let server = FakeEngine::start("1.57");
        server.reply("/version", reply.clone());
        let error = connect(&server).err().unwrap();
        assert!(
            matches!(error, EngineError::ConnectionLost { .. }),
            "{reply:?}: {error}"
        );
        assert!(error.to_string().contains("still runs"), "{error}");
    }
}

#[test]
fn an_error_of_the_engine_is_cleaned_before_display() {
    let server = FakeEngine::start("1.57");
    let message = "no\u{1b}[2J\u{202e}way";
    server.reply("/version", Reply::Json(500, json!({ "message": message })));
    let error = connect(&server).err().unwrap();
    assert!(matches!(error, EngineError::Refused { .. }), "{error}");
    let shown = error.to_string();
    assert!(shown.contains("no") && shown.contains("way"), "{shown}");
    assert!(!shown.contains(['\u{1b}', '\u{202e}']), "{shown}");
}

#[test]
fn only_reading_requests_are_sent_in_the_version_of_the_engine() {
    let server = FakeEngine::start("1.44");
    connect(&server)
        .unwrap()
        .snapshot(&CancelToken::new())
        .unwrap();
    let requests = server.list_requests();
    assert_eq!(requests[0], "/version");
    assert!(requests[1..].iter().all(|path| path.starts_with("/v1.44/")));
}

fn fail_after_answering(answer: &'static [u8]) -> EngineError {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("tcp://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut connection, _) = listener.accept().unwrap();
        let _ = connection.read(&mut [0; 1_024]);
        connection.write_all(answer).unwrap();
    });
    let error = fail_to_connect(&host);
    server.join().unwrap();
    error
}

#[test]
fn a_program_that_is_no_container_engine_is_not_understood() {
    let error = fail_after_answering(b"220 mail ready\r\n\r\n");
    assert!(
        matches!(error, EngineError::UnexpectedAnswer { .. }),
        "{error}"
    );
}

#[test]
fn docker_is_supported_from_version_23_on() {
    for (version, is_too_old) in [("1.41", true), ("1.42", false), ("1.57", false)] {
        let server = FakeEngine::start(version);
        let engine = connect(&server).unwrap();
        assert_eq!(engine.is_older_than_supported(), is_too_old, "{version}");
    }
    let podman = FakeEngine::start("1.41");
    podman.answer(
        "/version",
        json!({ "ApiVersion": "1.41", "Components": [{ "Name": "Podman Engine", "Version": "5" }] }),
    );
    assert!(!connect(&podman).unwrap().is_older_than_supported());
}
