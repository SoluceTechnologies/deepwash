use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;

pub fn list() -> Value {
    run("clean", &[])
}

pub fn remove(id: &str, preview: &Value) -> Value {
    let items = preview["items"].as_array().unwrap().iter();
    let ticked = items.filter(|item| item["ticked"] == true);
    let others = ticked.flat_map(|item| ["--exclude", item["id"].as_str().unwrap()]);
    let arguments: Vec<&str> = ["--apply", "--yes", "--select", id]
        .into_iter()
        .chain(others)
        .collect();
    run("clean", &arguments)
}

pub fn find_item(document: &Value, list: &str, start_of_id: &str) -> Value {
    let mut items = document[list].as_array().unwrap().iter();
    let found = items.find(|item| item["id"].as_str().unwrap().starts_with(start_of_id));
    found
        .unwrap_or_else(|| panic!("no {start_of_id} in {document:#}"))
        .clone()
}

pub fn run(command: &str, options: &[&str]) -> Value {
    println!("$ deepwash {command} --json {}", options.join(" "));
    let output = cargo_bin_cmd!("deepwash")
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
