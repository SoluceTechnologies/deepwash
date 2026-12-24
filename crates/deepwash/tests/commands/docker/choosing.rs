use std::net::TcpListener;

use deepwash_fake_engine::Stock;

use super::support::list_changes;
use crate::support::MadeUpHome;

#[test]
fn a_test_that_forgets_its_engine_reaches_none() {
    let home = MadeUpHome::new();
    for arguments in [
        &["docker"][..],
        &["docker", "--all"],
        &["docker", "--apply", "--yes"],
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 3, "{arguments:?} {}", ran.messages);
        assert!(ran.messages.contains("a-test-forgot-its-engine.invalid"));
    }
}

#[test]
fn remote_host_exits_3_without_connecting() {
    let home = MadeUpHome::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let host = format!("tcp://{}", listener.local_addr().unwrap());
    for options in [&[][..], &["--context", "default"], &["--apply", "--yes"]] {
        let mut command = home.command();
        command
            .arg("docker")
            .args(options)
            .env("DOCKER_HOST", &host);
        let output = command.output().unwrap();
        let messages = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{options:?} {messages}");
        assert!(messages.contains(&format!("--host {host}")), "{messages}");
        assert!(listener.accept().is_err(), "{options:?} connected");
    }
}

#[test]
fn a_named_remote_engine_cannot_be_missed() {
    let home = MadeUpHome::new();
    let engine = Stock::usual().serve_on_the_network();
    let ran = home.run(&["docker", "--host", &engine.host]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    let title = format!("REMOTE Docker engine '{}' at {}", engine.host, engine.host);
    assert!(ran.results.contains(&title), "{}", ran.results);
    let (_, document) = home.run_json(&["docker", "--host", &engine.host]);
    assert_eq!(document["engines"][0]["local"], false);
    assert_eq!(document["engines"][0]["address"], engine.host);
    assert_eq!(list_changes(&engine), [""; 0]);
}

#[test]
fn an_engine_named_in_a_way_that_cannot_work_is_bad_usage() {
    let home = MadeUpHome::new();
    for (options, words) in [
        (
            &["--context", "work", "--host", "tcp://server:1"][..],
            "Give only one of them",
        ),
        (&["--context", "missing"], "'missing' does not exist"),
        (&["--host", "http://server"], "is not an address"),
        (&["--host", ""], "is not an address"),
    ] {
        let arguments = [&["docker"], options].concat();
        let ran = home.run(&arguments);
        assert_eq!(ran.code, 2, "{options:?} {}", ran.messages);
        assert!(ran.messages.contains(words), "{}", ran.messages);
        assert_eq!(home.run_json(&arguments).0, 2);
    }
}

#[test]
fn a_password_in_an_address_is_never_repeated() {
    let home = MadeUpHome::new();
    for arguments in [
        &["docker", "--host", "tcp://me:secret@server:1"][..],
        &["docker", "--host=tcp://me:secret@server:1", "--unknown"],
        &["docker", "--context", "tcp://me:secret@server"],
        &["docker", "tcp://me:secret@server"],
        &["docker", "me:secret@server"],
        &["docker", "--hots=tcp://me:secret@server"],
        &["docker", "--all=tcp://me:secret@server"],
        &["docker", "tcp://container:secret@server"],
        &["docker", "container:secret@server:2375"],
        &["docker", "container:secret@tcp://me:secret@server"],
        &["docker", "container:me:secret@server@server"],
        &["docker", "containers:secret@server"],
        &["docker", "--host", "container:secret@server"],
        &["docker", "--host=container:secret@server", "--unknown"],
        &["docker", "--context", "volume:secret@server"],
    ] {
        for json in [&[][..], &["--json"]] {
            let ran = home.run(&[arguments, json].concat());
            assert_eq!(ran.code, 2, "{arguments:?} {}", ran.messages);
            let shown = format!("{}{}", ran.results, ran.messages);
            assert!(!shown.contains("secret"), "{arguments:?} {shown}");
        }
    }
}

#[test]
fn a_password_in_a_misspelled_option_is_never_repeated() {
    let home = MadeUpHome::new();
    for arguments in [
        &["purge", "--host:me:secret@server"][..],
        &["docker", "--host:me:secret@server"],
        &["purge", "-xme:secret@server"],
        &["history", "-me:secret@server"],
        &["config", "--context:tcp://me:secret@server"],
    ] {
        for json in [&[][..], &["--json"]] {
            let ran = home.run(&[arguments, json].concat());
            assert_eq!(ran.code, 2, "{arguments:?} {}", ran.messages);
            let shown = format!("{}{}", ran.results, ran.messages);
            assert!(!shown.contains("secret"), "{arguments:?} {shown}");
        }
    }
}

#[test]
fn an_identifier_given_in_the_wrong_place_is_shown_as_it_is() {
    let home = MadeUpHome::new();
    for identifier in [
        "container:abc@default",
        "image:sha256:abc@my-context",
        "volume:data@unix:///run/made-up/docker.sock",
        "network:n@npipe:////./pipe/docker_engine",
        "build_cache:older@tcp://server:2376",
    ] {
        let ran = home.run(&["docker", identifier]);
        assert_eq!(ran.code, 2);
        assert!(ran.messages.contains(identifier), "{}", ran.messages);
    }
}
