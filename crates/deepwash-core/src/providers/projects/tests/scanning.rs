use std::sync::mpsc;

use super::fixtures::Workshop;
use crate::model::{CancelToken, Provider, ProviderError, ScanEvent, Target, Tool};
use crate::safety::tests::fixtures::link_to_folder;

#[test]
fn links_are_neither_offered_nor_followed() {
    let workshop = Workshop::new();
    workshop.write("store/modules/package/index.js");
    workshop.write("app/package.json");
    workshop.write("app/package-lock.json");
    link_to_folder(
        &workshop.path("store/modules"),
        &workshop.path("app/node_modules"),
    );
    workshop.write("elsewhere/Cargo.toml");
    workshop.write("elsewhere/target/output");
    link_to_folder(&workshop.path("elsewhere"), &workshop.path("app/linked"));
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    assert!(found.is_offered(&workshop, "elsewhere/target"));
}

#[cfg(unix)]
#[test]
fn a_link_is_not_a_marker() {
    let workshop = Workshop::new();
    let real = workshop.write("real/Cargo.toml");
    workshop.write("app/target/output");
    std::os::unix::fs::symlink(real, workshop.path("app/Cargo.toml")).unwrap();
    assert!(workshop.scan().items.is_empty());
}

#[test]
fn a_project_inside_build_output_is_not_offered_separately() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    workshop.write("app/node_modules/tool/package.json");
    workshop.write("app/node_modules/tool/node_modules/dep/index.js");
    workshop.write("rust/Cargo.toml");
    workshop.write("rust/target/package/copy/Cargo.toml");
    workshop.write("rust/target/package/copy/target/output");
    let found = workshop.scan();
    assert_eq!(found.items.len(), 2, "{:#?}", found.list_ids());
}

#[test]
fn an_item_describes_what_will_be_removed() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    let found = workshop.scan();
    let item = found.get(&workshop, "app/target");
    assert_eq!(item.tool, Tool::Purge);
    assert_eq!(item.label, "target");
    assert_eq!(item.group, workshop.path("app").display().to_string());
    let Target::Path { path, root, .. } = &item.target else {
        panic!("{:?}", item.target);
    };
    assert_eq!(*path, workshop.path("app/target"));
    assert_eq!(
        *root,
        workshop
            .path("")
            .components()
            .collect::<std::path::PathBuf>()
    );
}

#[test]
fn a_cancelled_scan_says_so_and_offers_nothing() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    let cancel = CancelToken::new();
    cancel.cancel();
    let (sender, receiver) = mpsc::channel();
    let outcome = workshop
        .projects(&[workshop.path("")], &[])
        .scan(&cancel, &sender);
    drop(sender);
    assert_eq!(outcome, Err(ProviderError::Cancelled));
    assert!(
        !receiver
            .iter()
            .any(|event| matches!(event, ScanEvent::Item(_)))
    );
}
