use deepwash_fake_engine::{FakeEngine, Reply, Stock};
use serde_json::json;

use super::support::{list_changes, run, run_json};
use crate::support::MadeUpHome;

#[test]
fn stopped_engine_exits_4_and_names_the_next_step() {
    let home = MadeUpHome::new();
    let mut engine = FakeEngine::start("1.57");
    engine.stop();
    let next_step = if cfg!(target_os = "linux") {
        "systemctl start docker"
    } else {
        "Docker Desktop"
    };
    for options in [&[][..], &["--apply"], &["--all"]] {
        let ran = run(&home, &engine, options);
        assert_eq!(ran.code, 4, "{options:?} {}", ran.messages);
        assert!(ran.messages.contains(next_step), "{}", ran.messages);
        let (code, document) = run_json(&home, &engine, options);
        assert_eq!(code, 4);
        let message = document["errors"][0]["message"].as_str().unwrap();
        assert!(message.contains(next_step), "{message}");
        assert!(document["engines"][0]["problem"].is_string(), "{document}");
    }
}

#[cfg(unix)]
#[test]
fn docker_permission_denied_explains_group_or_rootless() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixStream;

    let (home, engine) = (MadeUpHome::new(), FakeEngine::start("1.57"));
    let socket = engine.host.strip_prefix("unix://").unwrap();
    set_permissions(socket, Permissions::from_mode(0o0)).unwrap();
    if UnixStream::connect(socket).is_ok() {
        crate::support::report_not_run("this user may open every socket");
        return;
    }
    let ran = run(&home, &engine, &[]);
    assert_eq!(ran.code, 4, "{}", ran.messages);
    for words in [
        "group",
        "as powerful as root",
        "rootless",
        "sudo deepwash docker",
    ] {
        assert!(ran.messages.contains(words), "{words}: {}", ran.messages);
    }
}

#[test]
fn an_answer_that_is_not_understood_exits_4() {
    let home = MadeUpHome::new();
    let engine = FakeEngine::start("1.57");
    engine.reply(
        "/containers/json",
        Reply::Json(500, json!({ "message": "broken" })),
    );
    let (code, document) = run_json(&home, &engine, &[]);
    assert_eq!(code, 4, "{document}");
    let message = document["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("broken"), "{message}");
}

#[test]
fn an_engine_that_is_too_old_is_listed_and_never_changed() {
    let home = MadeUpHome::new();
    let engine = Stock::usual().serve();
    engine.describe_version("1.40");
    for (options, code) in [(&[][..], 0), (&["--apply", "--yes"], 4)] {
        let ran = run(&home, &engine, options);
        assert_eq!(ran.code, code, "{} {}", ran.results, ran.messages);
        let shown = format!("{}{}", ran.results, ran.messages);
        assert!(shown.contains("older than Docker 23"), "{shown}");
    }
    assert_eq!(list_changes(&engine), [""; 0]);
}

#[test]
fn one_failure_exits_1_and_the_others_go() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let refusal = json!({ "message": "device or resource busy" });
    let route = "DELETE /images/sha256:0ld0ld0ld0ld";
    engine.reply(route, Reply::Json(409, refusal));
    let (code, document) = run_json(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["totals"]["removal"]["removed"], 2);
    assert_eq!(document["totals"]["removal"]["failed"], 1);
    let errors = document["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{document}");
    assert!(errors[0]["id"].as_str().unwrap().starts_with("image:"));
    assert!(errors[0]["message"].as_str().unwrap().contains("busy"));
    assert_eq!(list_changes(&engine).len(), 3);
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 1, "{}", ran.results);
    assert!(ran.results.contains("device or resource busy"));
}

#[test]
fn a_sandbox_refuses_every_object() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let arguments = ["docker", "--host", &engine.host, "--apply", "--yes"];
    let ran = home.run(&arguments);
    assert_eq!(ran.code, 3, "{}", ran.results);
    assert_eq!(list_changes(&engine), [""; 0]);
}
