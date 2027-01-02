use std::path::Path;

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;

pub fn list(installed: Option<&Path>) -> Value {
    run(installed, "clean", &[])
}

pub fn remove(installed: Option<&Path>, id: &str, preview: &Value) -> Value {
    let others = list_what_can_stay(id, preview).into_iter();
    let others = others.flat_map(|other| ["--exclude", other]);
    let arguments: Vec<&str> = ["--apply", "--yes", "--select", id]
        .into_iter()
        .chain(others)
        .collect();
    run(installed, "clean", &arguments)
}

fn list_what_can_stay<'preview>(id: &str, preview: &'preview Value) -> Vec<&'preview str> {
    let items = preview["items"].as_array().unwrap();
    let wanted = items.iter().find(|item| item["id"] == id).unwrap();
    let details = wanted["details"].as_array().unwrap().iter();
    let also = details.filter(|detail| detail["name"] == "May also change");
    let also = also.flat_map(|detail| detail["value"].as_str().unwrap().split(", "));
    let changed: Vec<&Path> = also.chain(wanted["path"].as_str()).map(Path::new).collect();
    let is_changed = |item: &Value| {
        let path = item["path"].as_str().map(Path::new);
        path.is_some_and(|path| {
            let mut changed = changed.iter();
            changed.any(|folder| path.starts_with(folder) || folder.starts_with(path))
        })
    };
    let others = items.iter().filter(|item| item["ticked"] == true);
    let others = others.filter(|item| item["id"] != id && !is_changed(item));
    others.map(|item| item["id"].as_str().unwrap()).collect()
}

pub fn find_item(document: &Value, list: &str, start_of_id: &str) -> Option<Value> {
    let mut items = document[list].as_array().unwrap().iter();
    let found = items.find(|item| item["id"].as_str().unwrap().starts_with(start_of_id));
    found.cloned()
}

pub fn run(installed: Option<&Path>, command: &str, options: &[&str]) -> Value {
    println!("$ deepwash {command} --json {}", options.join(" "));
    let mut program = installed.map_or_else(|| cargo_bin_cmd!("deepwash"), Command::new);
    let output = program
        .args([command, "--json"])
        .args(options)
        .env_remove("DEEPWASH_SANDBOX")
        .env_remove("SUDO_UID")
        .output()
        .unwrap();
    println!("{}", String::from_utf8_lossy(&output.stderr));
    println!("{}", String::from_utf8_lossy(&output.stdout));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn what_a_command_changes_too_is_not_excluded_with_the_other_items() {
    let describe = |id: &str, path: &str, is_ticked: bool| serde_json::json!({ "id": id, "path": path, "ticked": is_ticked, "details": [] });
    let mut command = describe("owner:pnpm-store-prune", "/home/me/store", false);
    command["details"] = serde_json::json!([
        { "name": "May also change", "value": "/home/me/.cache/pnpm, /home/me/pnpm" },
    ]);
    let preview = serde_json::json!({ "items": [
        command,
        describe("/home/me/.cache/pnpm", "/home/me/.cache/pnpm", true),
        describe("/home/me/.cache/pnpm/dlx", "/home/me/.cache/pnpm/dlx", true),
        describe("/home/me/.npm", "/home/me/.npm", true),
        describe("/home/me/.cargo", "/home/me/.cargo", false),
    ] });
    let others = list_what_can_stay("owner:pnpm-store-prune", &preview);
    assert_eq!(others, ["/home/me/.npm"]);
}
