use std::iter::once;

use super::directory::Directory;
use super::facts::VolumeInfo;
use super::listed::Listed;

pub const SEPARATORS: [char; 2] = ['/', '\\'];

pub struct VolumeFolders(Directory<String>);

impl VolumeFolders {
    pub fn read(volumes: &[Listed<VolumeInfo>]) -> Self {
        let folders = volumes.iter().map(|volume| volume.object.folder.as_ref());
        let comparable = folders.map(|folder| folder.map(|path| write_comparable(path)));
        Self(Directory::read(comparable))
    }

    pub fn find_sharing(&self, mounted: &str) -> Vec<usize> {
        let mounted = write_comparable(mounted);
        let ends_of_parts = mounted.match_indices('/').map(|(place, _)| place + 1);
        let same_or_above = once(0).chain(ends_of_parts);
        let same_or_above = same_or_above.flat_map(|end| self.0.find(&mounted[..end]));
        let same_or_inside = self.0.find_beginning_with(&mounted);
        same_or_above.chain(same_or_inside).collect()
    }
}

fn write_comparable(path: &str) -> String {
    let parts = path.split(SEPARATORS).filter(|part| !part.is_empty());
    let parts = parts.map(|part| format!("{}/", part.to_ascii_lowercase()));
    parts.collect()
}
