use std::time::{Duration, Instant};

use crate::exec::owner_fixtures::MadeUpSystem;
use crate::exec::probe::newest_version::explain;
use crate::exec::{NoAnswer, ProbeError, Program, ask_for_the_newest_version};
use crate::model::CancelToken;
use crate::update::NEWEST_VERSIONS;

fn ask(system: &MadeUpSystem) -> Result<Vec<u8>, NoAnswer> {
    ask_for_the_newest_version(&system.tools(), &CancelToken::new())
}

fn say(system: &MadeUpSystem) -> String {
    ask(system).unwrap_err().to_string()
}

#[test]
fn curl_gets_one_address_and_nothing_about_the_computer() {
    let system = MadeUpSystem::new();
    system.add_system_program(
        "curl",
        "printf '%s\\n' \"$@\" > arguments; /usr/bin/env > environment; printf answer",
    );
    assert_eq!(ask(&system).unwrap(), b"answer");
    let arguments = system.read("arguments");
    let arguments: Vec<&str> = arguments.lines().collect();
    assert_eq!(arguments[0], "--disable");
    assert_eq!(arguments.last(), Some(&NEWEST_VERSIONS));
    assert!(NEWEST_VERSIONS.starts_with("https://"));
    let has = |pair: [&str; 2]| arguments.windows(2).any(|found| found == pair);
    assert!(has(["--proto", "=https"]) && has(["--max-time", "10"]));
    assert!(has(["--user-agent", "deepwash"]));
    for harmful in ["--location", "--cookie", "--header", "--data", "--insecure"] {
        assert!(!arguments.contains(&harmful), "{harmful}");
    }
    let environment = system.read("environment");
    for secret in ["HOME=", "USER=", "PATH=/home", "LANG=", "LOGNAME="] {
        assert!(!environment.contains(secret), "{secret}: {environment}");
    }
}

#[test]
fn a_curl_in_the_path_of_the_person_is_never_started() {
    let system = MadeUpSystem::new();
    system.add_user_program("curl", ": > started; printf answer");
    assert!(matches!(ask(&system), Err(NoAnswer::NoCurl)));
    assert!(!system.root.join("started").exists());
}

#[test]
fn every_usual_failure_is_told_in_words_for_a_person() {
    for (code, message, told) in [
        (5, "Could not resolve proxy: proxy.invalid", "HTTPS_PROXY"),
        (6, "Could not resolve host: api.invalid", "no connection"),
        (7, "Failed to connect", "no connection"),
        (22, "The requested URL returned error: 403", "in an hour"),
        (22, "The requested URL returned error: 429", "in an hour"),
        (22, "The requested URL returned error: 500", "error: 500"),
        (28, "Operation timed out", "within 10 s"),
        (
            56,
            "Received HTTP code 407 from proxy after CONNECT",
            "name and a password",
        ),
        (
            7,
            "Failed to connect to api.invalid port 443 after 407 ms",
            "no connection",
        ),
        (
            28,
            "Operation timed out after 10407 milliseconds",
            "within 10 s",
        ),
        (35, "TLS connect error", "date and the time"),
        (
            56,
            "CONNECT tunnel failed, response 407",
            "name and a password",
        ),
        (60, "certificate is not yet valid", "date and the time"),
        (99, "something new", "something new"),
    ] {
        let system = MadeUpSystem::new();
        let script = format!("echo 'curl: ({code}) {message}' >&2; exit {code}");
        system.add_system_program("curl", &script);
        let said = say(&system);
        assert!(said.contains(told), "{code}: {said}");
    }
}

#[test]
fn an_answer_that_never_ends_is_cut_and_a_cancel_stops_the_question() {
    let system = MadeUpSystem::new();
    system.add_system_program(
        "curl",
        "while :; do echo 0123456789012345678901234567890; done",
    );
    assert!(say(&system).contains("wrote more"), "{}", say(&system));

    let slow = MadeUpSystem::new();
    slow.add_system_program("curl", "exec /bin/sleep 30");
    let cancel = CancelToken::new();
    cancel.cancel();
    let started = Instant::now();
    let answer = ask_for_the_newest_version(&slow.tools(), &cancel);
    assert!(matches!(answer, Err(NoAnswer::Cancelled)));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_curl_that_does_not_end_by_itself_counts_as_too_slow() {
    let program = Program::Curl;
    let limit = Duration::from_secs(12);
    let said = explain(ProbeError::TooSlow { program, limit }).to_string();
    assert!(said.contains("within 10 s"), "{said}");
}

#[test]
fn nothing_else_can_ask_curl() {
    let answer = crate::exec::probe(
        Program::Curl,
        &["https://example.invalid".as_ref()],
        None,
        Duration::from_secs(1),
        &CancelToken::new(),
    );
    assert!(matches!(answer, Err(ProbeError::NotReadOnly { .. })));
}
