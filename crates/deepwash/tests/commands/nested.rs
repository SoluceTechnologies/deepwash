use std::fs;
use std::path::{Path, PathBuf};

use crate::support::{MadeUpHome, create_file, is_there};

struct Nest {
    home: MadeUpHome,
    outer: PathBuf,
    inner: PathBuf,
}

impl Nest {
    fn create(inner_name: &str, project_file: &str) -> Self {
        let home = MadeUpHome::new();
        let outer = home.create_project_of("outer", 30, 100_000);
        let project = outer.join("gen").join("inner");
        create_file(&project.join(project_file), 30, 10);
        let inner = project.join(inner_name);
        create_file(&inner.join("file"), 30, 50_000);
        let roots = [home.locate(&["Projects"]), project];
        let roots = roots.map(|root| format!("'{}'", root.display()));
        home.write_config(&format!("purge_paths = [{}]", roots.join(", ")));
        Self { home, outer, inner }
    }

    fn assert_both_stay(&self) {
        assert!(is_there(&self.inner.join("file")));
        assert!(is_there(&self.outer.join("debug").join("app")));
    }
}

fn write_inner_name(inner: &Path) -> String {
    let project = inner.parent().unwrap();
    let names = [project.file_name().unwrap(), inner.file_name().unwrap()];
    PathBuf::from_iter(names).display().to_string()
}

#[test]
fn an_excluded_item_inside_another_one_keeps_both() {
    let nest = Nest::create("target", "Cargo.toml");
    let id = nest.home.identify(&nest.inner);
    let ran = nest.home.run(&["purge", "--apply", "--exclude", &id]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("excluded by --exclude"));
    let reason = "not selected: removing it would also remove '";
    assert!(ran.results.contains(reason), "{}", ran.results);
    assert!(ran.results.contains(&write_inner_name(&nest.inner)));
    nest.assert_both_stay();
}

#[test]
fn an_excluded_folder_keeps_everything_inside_it() {
    let nest = Nest::create("target", "Cargo.toml");
    let outer = nest.home.identify(&nest.outer);
    let inner = nest.home.identify(&nest.inner);
    for choice in [
        &["--exclude", &outer][..],
        &["--select", &inner, "--exclude", &outer],
    ] {
        let ran = nest.home.run(&[&["purge", "--apply"], choice].concat());
        assert_eq!(ran.code, 0, "{}", ran.messages);
        assert!(ran.results.contains("excluded by --exclude"));
        let reason = format!("not selected: it is inside '{outer}', which is excluded");
        assert!(ran.results.contains(&reason), "{}", ran.results);
        assert!(!ran.results.contains("would also remove"));
        nest.assert_both_stay();
    }
    let (_, document) = nest.home.run_json(&["purge", "--exclude", &outer]);
    let items = document["items"].as_array().unwrap();
    let inner = items.iter().find(|item| item["id"] == inner.as_str());
    let reason = format!("it is inside '{outer}', which is excluded");
    assert_eq!(inner.unwrap()["reasons_not_ticked"][0], reason.as_str());
    let excluded = items.iter().find(|item| item["id"] == outer.as_str());
    let reasons = &excluded.unwrap()["reasons_not_ticked"];
    assert_eq!(*reasons, serde_json::json!(["excluded by --exclude"]));
}

#[test]
fn an_excluded_folder_hidden_by_a_filter_keeps_what_is_inside_it() {
    let nest = Nest::create("target", "Cargo.toml");
    create_file(&nest.outer.join("new"), 0, 10);
    let outer = nest.home.identify(&nest.outer);
    let filtered = [
        "purge",
        "--apply",
        "--older-than",
        "14",
        "--exclude",
        &outer,
    ];
    let ran = nest.home.run(&filtered);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(
        ran.results.contains("Hidden by the filters: 1 item"),
        "{}",
        ran.results
    );
    nest.assert_both_stay();
}

#[test]
fn an_item_that_needs_to_be_named_keeps_the_one_around_it() {
    let nest = Nest::create(".terragrunt-cache", "terragrunt.hcl");
    assert_eq!(nest.home.run(&["purge", "--apply"]).code, 0);
    nest.assert_both_stay();

    let (outer, inner) = (
        nest.home.identify(&nest.outer),
        nest.home.identify(&nest.inner),
    );
    let ran = nest.home.run(&["purge", "--apply", "--select", &outer]);
    assert_eq!(ran.code, 3, "{}", ran.results);
    let inner_name = write_inner_name(&nest.inner);
    assert!(ran.messages.contains(&inner_name), "{}", ran.messages);
    nest.assert_both_stay();

    let both = ["purge", "--apply", "--select", &outer, "--select", &inner];
    assert_eq!(nest.home.run(&both).code, 0);
    assert!(!is_there(&nest.outer));
}

#[test]
fn an_item_hidden_by_a_filter_keeps_the_one_around_it() {
    let nest = Nest::create("target", "Cargo.toml");
    let filtered = ["purge", "--apply", "--min-size", "100K"];
    let ran = nest.home.run(&filtered);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("Hidden by the filters: 1 item"));
    nest.assert_both_stay();
}

#[test]
fn nested_ticked_items_count_once_in_the_totals() {
    let nest = Nest::create("target", "Cargo.toml");
    let (_, document) = nest.home.run_json(&["purge"]);
    let items = document["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{document}");
    let sizes = items.iter().map(|item| item["size"]["bytes"].as_u64());
    let biggest = sizes.max().unwrap();
    let total = &document["totals"]["ticked_size"]["bytes"];
    assert_eq!(total.as_u64(), biggest);
    let ran = nest.home.run(&["purge", "--apply"]);
    assert_eq!(ran.code, 0, "{}", ran.results);
    fs::symlink_metadata(&nest.outer).unwrap_err();
}

#[test]
fn a_named_item_does_not_depend_on_the_order_of_the_names() {
    let nest = Nest::create(".terragrunt-cache", "terragrunt.hcl");
    let refused = nest.home.create_refused_project("refused");
    let ids = [&nest.outer, &nest.inner, &refused].map(|item| nest.home.identify(item));
    let ran = nest.home.run(&[
        "purge", "--apply", "--select", &ids[0], "--select", &ids[1], "--select", &ids[2],
    ]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&nest.outer));
    assert!(is_there(&refused));
}

#[test]
fn an_item_that_went_with_the_one_around_it_is_not_an_error() {
    let nest = Nest::create("target", "Cargo.toml");
    let (code, document) = nest.home.run_json(&["purge", "--apply"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["errors"].as_array().unwrap().len(), 0);
    assert!(!is_there(&nest.outer));
}
