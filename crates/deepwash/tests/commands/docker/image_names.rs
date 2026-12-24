use deepwash_fake_engine::Stock;
use serde_json::json;

use super::support::{find_item, list_changes, list_ticked, run, run_json};
use crate::support::MadeUpHome;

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
fn an_image_known_in_two_repositories_is_ticked_and_goes_name_by_name_on_each_engine() {
    let home = MadeUpHome::new();
    for (engine_kind, repo_tags, repo_digests) in [
        ("classic store", &[][..], &[FIRST, SECOND][..]),
        ("containerd store", &[FIRST, SECOND], &[SECOND]),
        (
            "Podman",
            &[FIRST, SECOND],
            &[
                FIRST,
                FIRST_OF_OTHER_PLATFORM,
                SECOND,
                SECOND_OF_OTHER_PLATFORM,
            ],
        ),
    ] {
        let engine = stock_image(repo_tags, repo_digests).serve();
        let ran = run(&home, &engine, &["--apply", "--yes"]);
        assert_eq!(ran.code, 0, "{engine_kind} {}", ran.results);
        let names = format!("Repository and digest: {FIRST}, {SECOND}\n");
        assert!(
            ran.results.contains(&names),
            "{engine_kind} {}",
            ran.results
        );
        let changes = list_changes(&engine);
        let of_images = changes.iter().filter(|change| change.contains("/images/"));
        let expected = [FIRST, SECOND].map(|name| format!("DELETE /images/{name}"));
        assert_eq!(
            of_images.collect::<Vec<_>>(),
            expected.each_ref(),
            "{engine_kind}"
        );
    }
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
    run(&home, &engine, &["--apply", "--yes"]);
    let changes = list_changes(&engine);
    let of_images = changes.iter().filter(|change| change.contains("/images/"));
    assert_eq!(of_images.count(), names.len());
}
