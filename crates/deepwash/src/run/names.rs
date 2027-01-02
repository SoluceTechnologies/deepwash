use std::collections::{BTreeSet, HashMap};
use std::path;

use deepwash_core::model::Item;
use deepwash_core::providers::uninstall::is_left_by_what_is_gone;
use deepwash_core::sanitize::clean_text;

use super::{hold_applications, is_an_application};
use crate::exit::Failure;

pub struct ItemNames<'plan> {
    are_paths: bool,
    holds_applications: bool,
    ids_by_name: HashMap<&'plan str, BTreeSet<&'plan str>>,
    applications_by_name: HashMap<String, Vec<&'plan Item>>,
}

impl<'plan> ItemNames<'plan> {
    pub fn read(items: &'plan [Item]) -> Self {
        let mut ids_by_name: HashMap<&str, BTreeSet<&str>> = HashMap::new();
        for item in items {
            let path = item.find_path().and_then(|path| path.to_str());
            for name in [Some(item.id.as_str()), path].into_iter().flatten() {
                ids_by_name.entry(name).or_default().insert(&item.id);
            }
        }
        let is_named = |item: &&Item| is_an_application(item) || is_left_by_what_is_gone(item);
        let applications = items.iter().filter(is_named);
        let mut applications_by_name: HashMap<String, Vec<&Item>> = HashMap::new();
        for item in applications {
            let package = item.details.first().map(|(_, name)| name.as_str());
            let names = [Some(item.label.as_str()), package].into_iter().flatten();
            let names: BTreeSet<String> = names.map(str::to_lowercase).collect();
            for name in names {
                applications_by_name.entry(name).or_default().push(item);
            }
        }
        Self {
            holds_applications: hold_applications(items),
            applications_by_name,
            are_paths: items.iter().all(|item| item.find_path().is_some()),
            ids_by_name,
        }
    }

    pub fn find_ids(&self, given: &[String]) -> Result<Vec<String>, Failure> {
        let mut ids = Vec::new();
        for text in given {
            match self.find_id(text)? {
                found if !found.is_empty() => ids.extend(found),
                _ => {
                    for part in text.split(',') {
                        let found = self.find_id(part)?;
                        if found.is_empty() {
                            return Err(self.explain_unknown(part));
                        }
                        ids.extend(found);
                    }
                }
            }
        }
        Ok(ids)
    }

    fn find_id(&self, text: &str) -> Result<Vec<String>, Failure> {
        let without_end = text.trim_end_matches(path::is_separator);
        let mut spellings = [text, without_end].into_iter();
        let found = spellings.find_map(|spelling| self.ids_by_name.get(spelling));
        let Some(ids) = found else {
            return self.find_application(text);
        };
        if ids.len() > 1 {
            return Err(explain_ambiguous(text, ids));
        }
        Ok(ids.iter().map(ToString::to_string).collect())
    }

    fn find_application(&self, text: &str) -> Result<Vec<String>, Failure> {
        let named = self.applications_by_name.get(&text.to_lowercase());
        match named.map_or(&[][..], Vec::as_slice) {
            [] => Ok(Vec::new()),
            [only] => Ok(vec![only.id.clone()]),
            traces if traces.iter().all(|item| is_left_by_what_is_gone(item)) => {
                Ok(traces.iter().map(|item| item.id.clone()).collect())
            }
            several => Err(explain_several(text, several)),
        }
    }

    fn explain_unknown(&self, name: &str) -> Failure {
        let name = clean_text(name.as_ref());
        if self.holds_applications {
            return Failure::usage(format!(
                "no application has the name or the identifier '{name}', and nothing that one leaves behind has this path. Run 'deepwash uninstall --no-tui' to see the list"
            ));
        }
        let (known_by, given) = if self.are_paths {
            ("path or the identifier", "full path of one")
        } else {
            ("identifier", "identifier below one")
        };
        Failure::usage(format!(
            "no item has the {known_by} '{name}'. Run the same command without --select, --exclude and --apply to see the items, then give the {given}"
        ))
    }
}

fn explain_several(text: &str, applications: &[&Item]) -> Failure {
    let lines = applications.iter().map(|item| {
        let line = format!("  {} ({}): {}", item.label, item.group, item.id);
        clean_text(line.as_ref())
    });
    let lines: Vec<String> = lines.collect();
    Failure::usage(format!(
        "'{}' fits {} applications. Nothing was removed. Name one by its identifier:\n{}",
        clean_text(text.as_ref()),
        applications.len(),
        lines.join("\n")
    ))
}

fn explain_ambiguous(text: &str, ids: &BTreeSet<&str>) -> Failure {
    let text = clean_text(text.as_ref());
    let ids: Vec<&str> = ids.iter().copied().collect();
    let ids = clean_text(ids.join("' and '").as_ref());
    Failure::usage(format!(
        "'{text}' means two items: it is the identifier of one and the path of another. Their identifiers are '{ids}'. Name one by its path or by its identifier, whichever is not '{text}'"
    ))
}
