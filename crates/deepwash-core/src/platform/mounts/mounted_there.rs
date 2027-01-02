use std::path::{Path, PathBuf};

use super::{Mount, Mounts, ShownFolder};
use crate::platform::system::normalize_for_comparison;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MountedThere {
    Nothing,
    ItsOwnFolder,
    AnotherFolder(PathBuf),
    Unknown,
}

impl Mounts {
    pub(crate) fn find_what_is_mounted_at(&self, place: &Path) -> MountedThere {
        let place = normalize_for_comparison(place);
        let is_here = |mount: &&Mount| normalize_for_comparison(&mount.point) == place;
        let (here, elsewhere): (Vec<&Mount>, Vec<&Mount>) = self.mounts.iter().partition(is_here);
        let Some(shown) = here.iter().map(|mount| mount.shown.as_ref()).collect() else {
            return MountedThere::Unknown;
        };
        let shown: Vec<&ShownFolder> = shown;
        if shown.is_empty() {
            return MountedThere::Nothing;
        }
        let without_it = find_what_is_shown_from_above(&elsewhere, &place);
        let mut others = shown
            .into_iter()
            .filter(|shown| Some(shown.locate()) != without_it)
            .filter_map(|shown| find_other_folder(shown, &elsewhere, &place));
        others
            .next()
            .map_or(MountedThere::ItsOwnFolder, MountedThere::AnotherFolder)
    }
}

fn find_what_is_shown_from_above(mounts: &[&Mount], place: &Path) -> Option<(Vec<u8>, PathBuf)> {
    let above = mounts
        .iter()
        .filter(|mount| place.starts_with(&mount.point));
    let nearest = above.max_by_key(|mount| mount.point.components().count())?;
    let shown = nearest.shown.as_ref()?;
    let below = place.strip_prefix(&nearest.point).ok()?;
    Some((shown.device.clone(), shown.folder.join(below)))
}

fn find_other_folder(shown: &ShownFolder, mounts: &[&Mount], place: &Path) -> Option<PathBuf> {
    let other_names = mounts.iter().filter_map(|mount| {
        let outer = mount.shown.as_ref()?;
        let below = shown.folder.strip_prefix(&outer.folder).ok()?;
        (outer.device == shown.device).then(|| join(&mount.point, below))
    });
    let is_its_own = shown.is_a_top || shown.folder == place;
    let hidden = (!is_its_own).then(|| shown.folder.clone());
    other_names.into_iter().next().or(hidden)
}

fn join(folder: &Path, below: &Path) -> PathBuf {
    if below.as_os_str().is_empty() {
        return folder.to_path_buf();
    }
    folder.join(below)
}

impl ShownFolder {
    fn locate(&self) -> (Vec<u8>, PathBuf) {
        (self.device.clone(), self.folder.clone())
    }
}
