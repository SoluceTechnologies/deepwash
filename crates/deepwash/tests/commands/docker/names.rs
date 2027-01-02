use deepwash_fake_engine::{Reply, Stock};
use serde_json::json;

use super::support::{run, run_json};
use crate::support::MadeUpHome;

const HOSTILE: &str = "web\u{1b}[2J\u{202e}\u{7}\nNothing else";
const DANGEROUS: [char; 3] = ['\u{1b}', '\u{202e}', '\u{7}'];

fn stock_hostile_names() -> Stock {
    let mut stock = Stock::usual();
    stock.containers[0]["Names"] = json!([format!("/{HOSTILE}")]);
    stock.containers[0]["Labels"] = json!({ "com.docker.compose.project": HOSTILE });
    stock.containers[0]["Image"] = json!(HOSTILE);
    stock.images[3]["RepoTags"] = json!([format!("{HOSTILE}:1")]);
    stock.volumes[0]["Name"] = json!(HOSTILE);
    stock.networks[1]["Name"] = json!(HOSTILE);
    stock
}

#[test]
fn names_never_act_on_the_terminal() {
    let home = MadeUpHome::new();
    let engine = stock_hostile_names().serve();
    let message = json!({ "message": HOSTILE });
    let route = "DELETE /images/sha256:0ld0ld0ld0ld";
    engine.reply(route, Reply::Json(409, message));
    for options in [
        &[][..],
        &["--json"],
        &["--all"],
        &["--apply", "--yes"],
        &["--apply", "--yes", "--json"],
    ] {
        let ran = run(&home, &engine, options);
        for shown in [&ran.results, &ran.messages] {
            assert!(!shown.contains(DANGEROUS), "{options:?} {shown:?}");
            let forged = shown.lines().any(|line| line.starts_with("Nothing else"));
            assert!(!forged, "{options:?} {shown}");
        }
    }
    let history = home.run(&["history"]).results;
    assert!(history.contains("Nothing else"), "{history}");
    assert!(!history.contains(DANGEROUS), "{history:?}");
}

#[test]
fn a_hostile_context_name_is_cleaned() {
    let home = MadeUpHome::new();
    for option in ["--context", "--host"] {
        let ran = home.run(&["docker", option, HOSTILE]);
        assert_eq!(ran.code, 2);
        assert!(!ran.messages.contains(DANGEROUS), "{:?}", ran.messages);
    }
}

#[test]
fn an_identifier_of_a_hostile_name_can_be_given_back() {
    let home = MadeUpHome::new();
    let mut stock = Stock::usual();
    stock.volumes[0]["Name"] = json!("a,b c");
    let engine = stock.serve();
    let (_, document) = run_json(&home, &engine, &[]);
    let volume = super::support::find_item(&document, "a,b c");
    let id = volume["id"].as_str().unwrap();
    let (code, document) = run_json(&home, &engine, &["--select", id]);
    assert_eq!(code, 0, "{document}");
    let volume = super::support::find_item(&document, "a,b c");
    assert_eq!(volume["ticked"], true);
}
