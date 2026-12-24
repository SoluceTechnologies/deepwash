use std::collections::BTreeSet;
use std::fs;
use std::time::SystemTime;

use serde_json::Value;

use super::deepwash::Deepwash;
use super::engine::Engine;

const MOMENT_BETWEEN_THE_BUILDS: &str = "between-the-builds";

pub fn check(engine: &Engine, deepwash: &Deepwash) {
    if !engine.is_docker() {
        println!("Podman says nothing about its build cache");
        return;
    }
    keep_what_was_used_after_a_moment(engine);
    let listed = deepwash.list(&["--cache-older-than", "0"]);
    assert!(listed.is_ticked("build_cache", "older"));
    deepwash
        .remove(&["--cache-older-than", "0"])
        .assert_success();
    assert_eq!(list_records(engine, |_| true), BTreeSet::new());
}

fn keep_what_was_used_after_a_moment(engine: &Engine) {
    let file = engine.socket.with_file_name(MOMENT_BETWEEN_THE_BUILDS);
    let moment = fs::read_to_string(&file).unwrap();
    let moment = moment.trim();
    let is_old = |record: &Value| read_last_use(record) < moment;
    let old = list_records(engine, is_old);
    let new = list_records(engine, |record| !is_old(record));
    println!("Used before {moment}: {old:?}, and after: {new:?}");
    assert!(!old.is_empty() && !new.is_empty(), "two builds are needed");

    let written = fs::metadata(&file).unwrap().modified().unwrap();
    let age = SystemTime::now().duration_since(written).unwrap().as_secs();
    let filters = format!("%7B%22until%22%3A%5B%22{age}s%22%5D%7D");
    let path = format!("/build/prune?all=true&filters={filters}");
    engine.change("POST", &path, &[]).unwrap();
    assert_eq!(list_records(engine, |_| true), new);
}

fn list_records(engine: &Engine, is_wanted: impl Fn(&Value) -> bool) -> BTreeSet<String> {
    let records = engine.list_cache_records();
    let wanted = records.iter().filter(|record| is_wanted(record));
    wanted
        .map(|record| record["ID"].as_str().unwrap().to_string())
        .collect()
}

fn read_last_use(record: &Value) -> &str {
    let last_use = record["LastUsedAt"].as_str();
    last_use.or(record["CreatedAt"].as_str()).unwrap()
}
