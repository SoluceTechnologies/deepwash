use deepwash_fake_engine::{FakeEngine, Stock};
use serde_json::json;

use super::support::{find_item, list_changes, list_ticked, run, run_json};
use crate::support::MadeUpHome;

const ID: &str = "sha256:0ld0ld0ld0ld";
const FIRST: &str = "first@sha256:9";
const SECOND: &str = "mirror:5000/second@sha256:9";
const FIRST_OF_OTHER_PLATFORM: &str = "first@sha256:8";
const SECOND_OF_OTHER_PLATFORM: &str = "mirror:5000/second@sha256:8";

fn stock_image(repo_tags: &[&str], repo_digests: &[&str]) -> Stock {
    let mut stock = Stock::usual();
    stock.images[2]["RepoTags"] = json!(repo_tags);
    stock.images[2]["RepoDigests"] = json!(repo_digests);
    stock
}

#[test]
fn an_image_known_in_two_repositories_goes_name_by_name_on_each_engine() {
    let home = MadeUpHome::new();
    let of_podman = [
        FIRST,
        FIRST_OF_OTHER_PLATFORM,
        SECOND,
        SECOND_OF_OTHER_PLATFORM,
    ];
    for (engine_kind, repo_tags, repo_digests, is_ticked) in [
        ("classic store", &[][..], &[FIRST, SECOND][..], true),
        ("containerd store", &[FIRST, SECOND], &[SECOND], false),
        ("Podman", &[FIRST, SECOND], &of_podman, false),
    ] {
        let engine = stock_image(repo_tags, repo_digests).serve();
        let id = format!("image:sha256:0ld0ld0ld0ld@{}", engine.host);
        let (_, document) = run_json(&home, &engine, &[]);
        let items = document["items"].as_array().unwrap();
        let item = items.iter().find(|item| item["id"] == id).unwrap();
        assert_eq!(item["ticked"], is_ticked, "{engine_kind} {item}");
        let risk = if is_ticked { "safe" } else { "costly" };
        assert_eq!(item["risk"], risk, "{engine_kind}");

        let ran = run(&home, &engine, &["--select", &id, "--apply", "--yes"]);
        assert_eq!(ran.code, 0, "{engine_kind} {}", ran.results);
        let names = format!("Repository and digest: {FIRST}, {SECOND}\n");
        assert!(
            ran.results.contains(&names),
            "{engine_kind} {}",
            ran.results
        );
        assert_eq!(
            list_changed_images(&engine),
            [FIRST, SECOND],
            "{engine_kind}"
        );
    }
}

#[test]
fn an_image_that_somebody_stored_by_its_digest_stays_by_default() {
    let (home, engine) = (MadeUpHome::new(), stock_image(&[FIRST], &[FIRST]).serve());
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{}", ran.results);
    assert_eq!(list_changed_images(&engine), [""; 0]);
    let reason = "not selected: it is stored under a name by digest";
    assert!(ran.results.contains(reason), "{}", ran.results);
}

fn list_changed_images(engine: &FakeEngine) -> Vec<String> {
    let changes = list_changes(engine).into_iter();
    let names = changes.filter_map(|change| {
        let name = change.strip_prefix("DELETE /images/")?;
        Some(name.to_string())
    });
    names.collect()
}

#[test]
fn a_name_by_digest_beside_a_tag_is_shown_and_goes_when_the_image_is_chosen() {
    let home = MadeUpHome::new();
    for (repo_tags, repo_digests) in [
        (&["app:1"][..], &[SECOND][..]),
        (&["app:1", SECOND], &["app@sha256:9"]),
    ] {
        let engine = stock_image(repo_tags, repo_digests).serve();
        let id = format!("image:sha256:0ld0ld0ld0ld@{}", engine.host);
        let options = ["--select", &id, "--apply", "--yes"];
        let (code, document) = run_json(&home, &engine, &options);
        assert_eq!(code, 0, "{document}");
        let details = find_item(&document, "app:1")["details"].to_string();
        assert!(details.contains(SECOND), "{details}");
        for name in ["app:1", SECOND] {
            let expected = format!("DELETE /images/{name}");
            assert!(list_changes(&engine).contains(&expected), "{name}");
        }
        let unticked = run_json(&home, &engine, &[]).1;
        assert!(!list_ticked(&unticked).contains(&"app:1"), "{unticked}");
    }
}

#[test]
fn every_name_that_goes_is_shown_in_the_text_and_in_the_document() {
    let home = MadeUpHome::new();
    let names: Vec<String> = (1..8).map(|number| format!("r{number}@sha256:9")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let engine = stock_image(&names, &names[..1]).serve();
    let shown = run(&home, &engine, &[]).results;
    let (_, document) = run_json(&home, &engine, &[]);
    for name in &names {
        assert!(shown.contains(name), "{name} is not in {shown}");
        assert!(document["items"].to_string().contains(name), "{name}");
    }
    let id = format!("image:sha256:0ld0ld0ld0ld@{}", engine.host);
    run(&home, &engine, &["--select", &id, "--apply", "--yes"]);
    assert_eq!(list_changed_images(&engine), names);
}

#[test]
fn an_image_with_a_single_or_no_real_name_is_asked_to_go_in_one_request() {
    let home = MadeUpHome::new();
    for (repo_tags, repo_digests, asked) in [
        (&["<none>:<none>"][..], &["<none>@<none>"][..], ID),
        (&[], &["sha256:0ld0ld0ld0ld"], ID),
        (&[], &[FIRST], ID),
        (&[FIRST], &[FIRST], ID),
        (&["app:1"], &["sha256:0ld0ld0ld0ld"], "app:1"),
    ] {
        let engine = stock_image(repo_tags, repo_digests).serve();
        let id = format!("image:{ID}@{}", engine.host);
        let ran = run(&home, &engine, &["--select", &id, "--apply", "--yes"]);
        assert_eq!(ran.code, 0, "{repo_tags:?} {}", ran.results);
        assert_eq!(list_changed_images(&engine), [asked], "{repo_tags:?}");
        assert!(!ran.results.contains("from sha256"), "{}", ran.results);
    }
}
