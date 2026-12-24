use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::model::{Item, Target};
use crate::platform::{Kind, metadata, resolve_path};
use crate::sanitize::clean_text;

pub struct SelectedPlaces<'plan> {
    items: &'plan [&'plan Item],
    places: Vec<PathBuf>,
    first_item_at: HashMap<PathBuf, usize>,
}

impl<'plan> SelectedPlaces<'plan> {
    pub fn locate(items: &'plan [&'plan Item]) -> Self {
        let places: Vec<PathBuf> = items.iter().map(|item| locate_item(item)).collect();
        let mut first_item_at = HashMap::new();
        for (index, place) in places.iter().enumerate() {
            first_item_at.entry(place.clone()).or_insert(index);
        }
        Self {
            items,
            places,
            first_item_at,
        }
    }

    pub fn explain_overlap(&self, index: usize) -> Option<String> {
        let place = self.places.get(index)?;
        let find_item_at = |folder: &Path| self.first_item_at.get(folder).copied();
        if let Some(twin) = find_item_at(place).filter(|first| *first != index) {
            return Some(self.describe("the same as", twin));
        }
        let holder = place.ancestors().skip(1).find_map(find_item_at)?;
        Some(self.describe("inside", holder))
    }

    fn describe(&self, relation: &str, other: usize) -> String {
        let label = self.items.get(other).map_or("", |item| &item.label);
        let label = clean_text(label.as_ref());
        format!(
            "it is {relation} '{label}', which is selected too. See what is reported for that one"
        )
    }
}

pub fn locate_item(item: &Item) -> PathBuf {
    match &item.target {
        Target::Path { path, .. } => find_real_place(path).unwrap_or_else(|| path.clone()),
        Target::Docker { .. } => PathBuf::new(),
    }
}

fn find_real_place(path: &Path) -> Option<PathBuf> {
    if metadata(path).ok()?.kind == Kind::Symlink {
        return Some(resolve_path(path.parent()?).ok()?.join(path.file_name()?));
    }
    resolve_path(path).ok()
}
