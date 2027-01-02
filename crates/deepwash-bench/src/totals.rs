use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::dates::pick_modification_time;
use crate::platform::{SizeCounter, set_modification_time};

pub struct TreeMeasure<'a> {
    root: &'a Path,
    seed: u64,
    pub entries: u64,
    pub files: u64,
    pub sizes: SizeCounter,
}

pub fn set_modification_times_and_measure<'a>(
    root: &'a Path,
    folder: &Path,
    seed: u64,
) -> io::Result<TreeMeasure<'a>> {
    let mut measure = TreeMeasure {
        root,
        seed,
        entries: 0,
        files: 0,
        sizes: SizeCounter::default(),
    };
    measure.visit(folder)?;
    Ok(measure)
}

impl TreeMeasure<'_> {
    fn visit(&mut self, folder: &Path) -> io::Result<()> {
        let listing = match fs::read_dir(folder) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied => return Ok(()),
            listing => listing?,
        };
        for entry in listing {
            let path = entry?.path();
            let metadata_of_link_itself = fs::symlink_metadata(&path)?;
            if metadata_of_link_itself.is_dir() {
                self.visit(&path)?;
            }
            let relative_path = path.strip_prefix(self.root).map_err(io::Error::other)?;
            set_modification_time(&path, pick_modification_time(self.seed, relative_path))?;
            self.entries += 1;
            self.files += u64::from(metadata_of_link_itself.is_file());
            self.sizes.count_entry(&metadata_of_link_itself);
        }
        Ok(())
    }
}
