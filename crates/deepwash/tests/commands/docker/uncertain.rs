use deepwash_fake_engine::{FakeEngine, Reply, STOPPED, Stock};
use serde_json::{Value, json};

use super::support::{find_item, run, run_json};
use crate::support::MadeUpHome;

const NOT_KNOWN: &str = "it is not known whether it was removed";

fn serve(route: &str, reply: Reply) -> FakeEngine {
    let engine = Stock::usual().serve();
    engine.reply(route, reply);
    engine
}

fn assert_unknown(document: &Value, name: &str) {
    let result = &find_item(document, name)["result"];
    assert_eq!(result["outcome"], "failed", "{result}");
    assert_eq!(result["bytes"], Value::Null, "{result}");
    assert_eq!(result["certainty"], "unknown", "{result}");
    let removal = &document["totals"]["removal"];
    assert_eq!(removal["certainty"], "at_least", "{removal}");
    assert_eq!(removal["failed"], 1, "{removal}");
}

#[test]
fn an_object_that_may_be_gone_is_never_shown_as_nothing_freed() {
    let home = MadeUpHome::new();
    let container = format!("DELETE /containers/{STOPPED}");
    let image = "DELETE /images/sha256:0ld0ld0ld0ld";
    let broken = Reply::Json(500, json!({ "message": "broken" }));
    let nameless = "image without a name, 0ld0ld0ld0ld";
    for (name, route, reply, words) in [
        ("shop-web-1", &*container, Reply::HangsUp, NOT_KNOWN),
        (
            "shop-web-1",
            &container,
            broken,
            "may be partly or wholly gone",
        ),
        (nameless, image, Reply::CutInTheMiddle, NOT_KNOWN),
    ] {
        let engine = serve(route, reply.clone());
        let ran = run(&home, &engine, &["--apply", "--yes"]);
        assert_eq!(ran.code, 1, "{}", ran.results);
        assert!(ran.results.contains(words), "{}", ran.results);
        let engine = serve(route, reply);
        let (code, document) = run_json(&home, &engine, &["--apply", "--yes"]);
        assert_eq!(code, 1);
        assert_unknown(&document, name);
    }
    let history = home.run(&["history"]).results;
    let total = "removed 2 items, at least 1.8 GB, failed 1";
    assert_eq!(history.matches(total).count(), 4, "{history}");
}

#[test]
fn an_image_that_lost_one_of_two_names_says_which() {
    let home = MadeUpHome::new();
    let busy = || Reply::Json(409, json!({ "message": "busy" }));
    let route = "DELETE /images/tools:latest";
    let engine = serve(route, busy());
    let id = format!("image:sha256:tools@{}", engine.host);
    let options = ["--apply", "--yes", "--select", &id];
    let ran = run(&home, &engine, &options);
    assert_eq!(ran.code, 1);
    assert!(ran.results.contains("tools:2"), "{}", ran.results);
    let expected = "the image itself is still there";
    assert!(ran.results.contains(expected), "{}", ran.results);
    let engine = serve(route, busy());
    let id = format!("image:sha256:tools@{}", engine.host);
    let options = ["--apply", "--yes", "--select", &id];
    let (_, document) = run_json(&home, &engine, &options);
    assert_unknown(&document, "tools:2, tools:latest");
}
