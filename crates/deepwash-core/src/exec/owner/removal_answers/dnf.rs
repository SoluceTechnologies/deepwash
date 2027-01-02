use serde_json::Value;

use super::nevra::read_nevra;
use super::{ANOTHER_FORM, Answer, CHANGES_MORE, Removed, TAKES_ORPHANS};

const KNOWN_KEYS: [&str; 2] = ["rpms", "version"];
const START_OF_THE_KNOWN_FORM: &str = "1.";
const REMOVES: &str = "Remove";
const BECAUSE_NOTHING_NEEDS_IT: &str = "Clean";

pub(super) fn read(text: &str) -> Answer {
    let transaction: Value = serde_json::from_str(text).map_err(|_| ANOTHER_FORM)?;
    let transaction = transaction.as_object().ok_or(ANOTHER_FORM)?;
    let form = transaction.get("version").and_then(Value::as_str);
    if !form.is_some_and(|form| form.starts_with(START_OF_THE_KNOWN_FORM)) {
        return Err(ANOTHER_FORM);
    }
    let is_empty = |value: &Value| value.as_array().is_some_and(Vec::is_empty);
    let mut others = transaction.iter();
    if others.any(|(key, value)| !KNOWN_KEYS.contains(&key.as_str()) && !is_empty(value)) {
        return Err(CHANGES_MORE);
    }
    let packages = transaction.get("rpms").and_then(Value::as_array);
    packages
        .ok_or(ANOTHER_FORM)?
        .iter()
        .map(read_step)
        .collect()
}

fn read_step(step: &Value) -> Result<Removed, &'static str> {
    let find = |key: &str| step.get(key).and_then(Value::as_str).ok_or(ANOTHER_FORM);
    if find("action")? != REMOVES {
        return Err(CHANGES_MORE);
    }
    if find("reason")? == BECAUSE_NOTHING_NEEDS_IT {
        return Err(TAKES_ORPHANS);
    }
    read_nevra(find("nevra")?).ok_or(ANOTHER_FORM)
}
