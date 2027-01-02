use std::fs;
use std::path::PathBuf;

use serde_json::Value;
use tempfile::TempDir;

use crate::support::{MadeUpHome, Ran, create_file, is_there};

const NOWHERE_ELSE: &str = "may hold something that exists nowhere else";

pub struct OutsideAnyRepository {
    _folder: TempDir,
    pub root: PathBuf,
    pub dist: PathBuf,
}

impl OutsideAnyRepository {
    pub fn new() -> Self {
        let folder = if cfg!(unix) {
            TempDir::new_in("/tmp")
        } else {
            TempDir::new()
        };
        let folder = folder.unwrap();
        let root = folder.path().to_path_buf();
        let project = root.join("app");
        create_file(&project.join("package.json"), 30, 2);
        let dist = project.join("dist");
        create_file(&dist.join("handmade.txt"), 30, 10);
        Self {
            _folder: folder,
            root,
            dist,
        }
    }

    pub fn run(&self, home: &MadeUpHome, arguments: &[&str]) -> Ran {
        let mut command = home.command();
        command.env("DEEPWASH_SANDBOX", &self.root);
        let output = command
            .arg("purge")
            .arg(&self.root)
            .args(arguments)
            .output();
        let output = output.unwrap();
        Ran {
            code: output.status.code().unwrap(),
            results: String::from_utf8(output.stdout).unwrap(),
            messages: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

fn find_only_item(document: &str) -> Value {
    let document: Value = serde_json::from_str(document).unwrap();
    assert_eq!(document["items"].as_array().unwrap().len(), 1, "{document}");
    document["items"][0].clone()
}

#[test]
fn a_folder_that_git_does_not_vouch_for_goes_only_when_it_is_named() {
    let (home, project) = (MadeUpHome::new(), OutsideAnyRepository::new());
    let shown = project.run(&home, &[]);
    assert!(shown.results.contains(NOWHERE_ELSE), "{shown:?}");
    let item = find_only_item(&project.run(&home, &["--json"]).results);
    assert_eq!(item["risk"], "data");
    assert_eq!(item["ticked"], false);
    let reasons = item["reasons_not_ticked"].to_string();
    assert!(reasons.contains(NOWHERE_ELSE), "{reasons}");
    let id = item["id"].as_str().unwrap();
    assert_eq!(project.run(&home, &["--apply", "--yes"]).code, 0);
    assert!(is_there(&project.dist));
    let ran = project.run(&home, &["--apply", "--yes", "--select", id]);
    assert!(ran.results.contains("Removed 1 item"), "{ran:?}");
    assert!(ran.results.contains(NOWHERE_ELSE), "{ran:?}");
    assert!(!is_there(&project.dist));
    assert!(fs::exists(&project.root).unwrap());
}

pub fn create_project_with_a_clone(home: &MadeUpHome) -> PathBuf {
    let target = home.create_project("app");
    let clone = target.join("clone");
    create_file(&clone.join("never-committed.txt"), 30, 10);
    create_file(&clone.join(".git").join("HEAD"), 30, 10);
    target
}

#[test]
fn output_that_holds_a_repository_goes_only_when_it_is_named() {
    let home = MadeUpHome::new();
    let target = create_project_with_a_clone(&home);
    let shown = home.run(&["purge"]);
    let sentence = "it holds a Git repository, where some work may not be saved elsewhere";
    assert!(shown.results.contains(sentence), "{shown:?}");
    let (_, document) = home.run_json(&["purge"]);
    let item = &document["items"][0];
    assert_eq!(item["risk"], "data", "{item}");
    assert_eq!(item["ticked"], false);
    assert_eq!(home.run(&["purge", "--apply", "--yes"]).code, 0);
    assert!(is_there(&target));
    let id = item["id"].as_str().unwrap();
    let ran = home.run(&["purge", "--apply", "--yes", "--select", id]);
    assert!(ran.results.contains(sentence), "{ran:?}");
    assert!(!is_there(&target));
}

#[cfg(unix)]
pub fn create_environment_with_work_inside(home: &MadeUpHome) -> PathBuf {
    let project = home.locate(&["Projects", "lab"]);
    create_file(&project.join("pyproject.toml"), 30, 1);
    let environment = project.join(".venv");
    create_file(&environment.join("pyvenv.cfg"), 30, 1);
    create_file(&environment.join("src").join("mine.py"), 30, 1);
    environment
}
