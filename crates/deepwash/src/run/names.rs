use std::collections::{BTreeSet, HashMap};
use std::path;

use deepwash_core::model::{Item, Tool};
use deepwash_core::sanitize::clean_text;

use crate::exit::Failure;

pub struct ItemNames<'plan> {
    are_paths: bool,
    ids_by_name: HashMap<&'plan str, BTreeSet<&'plan str>>,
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
        Self {
            are_paths: !items.iter().any(|item| item.tool == Tool::Docker),
            ids_by_name,
        }
    }

    pub fn find_ids(&self, given: &[String]) -> Result<Vec<String>, Failure> {
        let mut ids = Vec::new();
        for text in given {
            match self.find_id(text)? {
                Some(id) => ids.push(id),
                None => {
                    for part in text.split(',') {
                        ids.push(
                            self.find_id(part)?
                                .ok_or_else(|| self.explain_unknown(part))?,
                        );
                    }
                }
            }
        }
        Ok(ids)
    }

    fn find_id(&self, text: &str) -> Result<Option<String>, Failure> {
        let without_end = text.trim_end_matches(path::is_separator);
        let mut spellings = [text, without_end].into_iter();
        let found = spellings.find_map(|spelling| self.ids_by_name.get(spelling));
        let Some(ids) = found else {
            return Ok(None);
        };
        if ids.len() > 1 {
            return Err(explain_ambiguous(text, ids));
        }
        Ok(ids.first().map(|id| id.to_string()))
    }

    fn explain_unknown(&self, name: &str) -> Failure {
        let name = clean_text(name.as_ref());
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

fn explain_ambiguous(text: &str, ids: &BTreeSet<&str>) -> Failure {
    let text = clean_text(text.as_ref());
    let ids: Vec<&str> = ids.iter().copied().collect();
    let ids = clean_text(ids.join("' and '").as_ref());
    Failure::usage(format!(
        "'{text}' means two items: it is the identifier of one and the path of another. Their identifiers are '{ids}'. Name one by its path or by its identifier, whichever is not '{text}'"
    ))
}
