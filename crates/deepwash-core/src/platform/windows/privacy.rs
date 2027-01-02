use std::fs::File;
use std::io;
use std::path::Path;

pub(crate) fn restrict_folder_to_owner(_folder: &Path) -> io::Result<()> {
    Ok(())
}

pub(crate) fn restrict_file_to_owner(_file: &File) -> io::Result<()> {
    Ok(())
}
