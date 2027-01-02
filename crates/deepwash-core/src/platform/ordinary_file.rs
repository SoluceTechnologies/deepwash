use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;

pub(crate) fn open_ordinary_file(path: &Path) -> io::Result<File> {
    #[cfg(test)]
    super::questions::note_question(path);
    check_is_ordinary(&fs::metadata(path)?)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    never_wait_for_a_writer(&mut options);
    let file = options.open(path)?;
    check_is_ordinary(&file.metadata()?)?;
    Ok(file)
}

#[cfg(unix)]
fn never_wait_for_a_writer(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;

    options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
}

fn check_is_ordinary(found: &fs::Metadata) -> io::Result<()> {
    if found.is_file() {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "it is not an ordinary file",
    ))
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests make the files that they open in their own temporary folder"
)]
mod tests;
