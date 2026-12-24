use std::collections::HashSet;

use super::fixtures::*;
use crate::model::{DockerKind, Plan, Target};
use crate::providers::docker::plan::identity::identify;
use crate::providers::docker::{ContainerState, Endpoint, Snapshot};

const LONG: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn describe_same_names(engine: &str) -> Snapshot {
    Snapshot {
        endpoint: describe_endpoint(engine),
        containers: vec![describe_container("same", ContainerState::Exited)],
        images: vec![describe_dangling_image("same")],
        volumes: vec![describe_volume("same")],
        networks: vec![describe_network("same")],
        cache: Some(vec![describe_record("a", 1), describe_record("b", 30)]),
        ..describe_engine()
    }
}

#[test]
fn two_engines_with_the_same_names_never_share_an_identifier_or_a_group() {
    let [first, second] = ["default", "podman"].map(|name| plan(&describe_same_names(name)));
    let count = first.items.len() + second.items.len();
    let list_ids = |plan: &Plan| {
        plan.items
            .iter()
            .map(|item| item.id.clone())
            .collect::<Vec<_>>()
    };
    let ids: HashSet<String> = [&first, &second].into_iter().flat_map(list_ids).collect();
    assert_eq!((count, ids.len()), (12, 12));
    for (one, other) in first.items.iter().zip(&second.items) {
        assert_ne!(one.group, other.group);
        assert_ne!(one.target, other.target);
    }
    let merged = Plan {
        items: first.items.into_iter().chain(second.items).collect(),
        ..Plan::default()
    };
    assert_eq!(list_ticked(&merged).len(), 6);
}

#[test]
fn an_identifier_is_whole_and_does_not_change_from_one_scan_to_the_next() {
    let image = format!("sha256:{LONG}");
    let snapshot = Snapshot {
        containers: vec![describe_container(LONG, ContainerState::Exited)],
        images: vec![describe_dangling_image(&image)],
        ..describe_engine()
    };
    let plan = plan(&snapshot);
    let ids: Vec<&str> = plan.items.iter().map(|item| item.id.as_str()).collect();
    let container = format!("container:{LONG}@default");
    assert_eq!(ids, [container, format!("image:sha256:{LONG}@default")]);
    assert_eq!(plan, super::fixtures::plan(&snapshot));
}

#[test]
fn an_identifier_needs_no_quotes_in_any_shell() {
    let hostile = "a b,c'd\"e$f`g\\h&i|j;k(l)m{n}o*p?q!r~s^t<u>v#w=x%y@z\u{202E}é\n[]";
    let id = identify(DockerKind::Volume, hostile, &describe_endpoint(hostile));
    let is_plain =
        |character: char| character.is_ascii_alphanumeric() || "-_.+:/@%".contains(character);
    assert!(id.chars().all(is_plain), "{id}");
    assert_eq!(id.matches('@').count(), 1);
}

#[test]
fn different_names_never_give_the_same_identifier() {
    let identify = |object: &str, engine: &str| {
        identify(DockerKind::Volume, object, &describe_endpoint(engine))
    };
    assert_ne!(identify("a@b", "c"), identify("a", "b@c"));
    assert_ne!(identify("a b", "c"), identify("a%20b", "c"));
}

#[test]
fn the_target_names_the_address_of_the_engine() {
    let plan = plan(&describe_same_names("default"));
    let expected: Endpoint = describe_endpoint("default");
    for item in &plan.items {
        let Target::Docker { engine, .. } = &item.target else {
            panic!("only engine objects are listed");
        };
        assert_eq!(*engine, expected.host);
    }
}
