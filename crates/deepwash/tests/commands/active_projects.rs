use std::fs;
use std::path::Path;
use std::process::Command;

use crate::support::{MadeUpHome, create_file, is_there};

const ACTIVE: &str = "its project changed in the last 7 days";

#[test]
fn old_output_of_an_active_project_is_listed_unticked_and_goes_only_when_named() {
    let home = MadeUpHome::new();
    let quiet = home.create_project("quiet");
    let active = home.create_project("active");
    create_file(&active.with_file_name("src").join("main.rs"), 1, 10);
    let shown = home.run(&["purge"]);
    assert!(shown.results.contains(ACTIVE), "{}", shown.results);
    assert!(shown.results.contains("30 days"), "{}", shown.results);
    let id = home.identify(&active);
    let (_, document) = home.run_json(&["purge"]);
    let items = document["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{document}");
    for item in items {
        let is_active = item["id"] == id.as_str();
        assert_eq!(item["ticked"], !is_active, "{item}");
        let reasons = item["reasons_not_ticked"].to_string();
        assert_eq!(reasons.contains(ACTIVE), is_active, "{item}");
    }
    assert_eq!(home.run(&["purge", "--apply", "--yes"]).code, 0);
    assert!(is_there(&active));
    assert!(!is_there(&quiet));
    let ran = home.run(&["purge", "--apply", "--yes", "--select", &id]);
    assert_eq!(ran.code, 0, "{}{}", ran.results, ran.messages);
    assert!(!is_there(&active));
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test makes a repository of its own"
)]
fn create_repository(home: &MadeUpHome, folder: &Path, ignored: &str) {
    fs::write(folder.join(".gitignore"), ignored).unwrap();
    for arguments in [&["init", "--quiet"][..], &["add", "."]] {
        let mut git = home.isolate(Command::new("git"));
        git.env("GIT_CONFIG_NOSYSTEM", "1").args(arguments);
        assert!(git.current_dir(folder).status().unwrap().success());
    }
}

fn list_ticks(home: &MadeUpHome) -> Vec<(String, bool)> {
    let (_, document) = home.run_json(&["purge"]);
    let items = document["items"].as_array().unwrap().iter();
    let mut ticks: Vec<_> = items
        .map(|item| {
            let project = Path::new(item["project"].as_str().unwrap());
            let name = project.file_name().unwrap().to_str().unwrap();
            (name.to_string(), item["ticked"].as_bool().unwrap())
        })
        .collect();
    ticks.sort();
    ticks
}

#[test]
fn a_change_in_one_half_of_a_repository_unticks_the_other_half() {
    for is_repository in [false, true] {
        let home = MadeUpHome::new();
        let backend = home.create_project("shop/backend");
        home.create_project("shop/frontend");
        let shop = backend.ancestors().nth(2).unwrap();
        if is_repository {
            create_repository(&home, shop, "target\n");
        }
        let expected = |backend, frontend| {
            [
                ("backend".to_string(), backend),
                ("frontend".to_string(), frontend),
            ]
        };
        assert_eq!(list_ticks(&home), expected(true, true));
        create_file(&shop.join("frontend/src/main.rs"), 0, 10);
        assert_eq!(list_ticks(&home), expected(!is_repository, false));
    }
}

#[test]
fn hidden_files_and_logs_are_no_change_of_a_project() {
    let home = MadeUpHome::new();
    let project = home.create_project("app").with_file_name("");
    for name in [
        ".env",
        ".idea/workspace.xml",
        "server.log",
        "app.tsbuildinfo",
    ] {
        create_file(&project.join(name), 0, 10);
    }
    assert_eq!(list_ticks(&home), [("app".to_string(), true)]);
    create_file(&project.join("notes.txt"), 0, 10);
    assert_eq!(list_ticks(&home), [("app".to_string(), false)]);
}

#[test]
fn a_home_that_is_a_repository_is_no_project() {
    let home = MadeUpHome::new();
    home.create_project("app");
    create_file(&home.locate(&["Projects", "letter.txt"]), 0, 10);
    create_repository(&home, &home.home, "target\n");
    assert_eq!(list_ticks(&home), [("app".to_string(), true)]);
}
