use std::fs::File;
use std::io::{self, Write};

const ROOM: usize = 1_000_000;

pub(super) struct PrivateFile {
    pub kept: File,
    pub given: File,
}

impl PrivateFile {
    pub fn open() -> io::Result<Self> {
        let file = open_private_file()?;
        file.check_has_room()?;
        Ok(file)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "empties a file without a name that exec made itself"
    )]
    pub fn empty(&self) -> io::Result<()> {
        self.kept.set_len(0)
    }

    pub(super) fn check_has_room(&self) -> io::Result<()> {
        (&self.kept).write_all(&vec![0; ROOM])?;
        self.empty()
    }
}

#[cfg(target_os = "linux")]
fn open_private_file() -> io::Result<PrivateFile> {
    use rustix::fs::{MemfdFlags, OFlags, fcntl_setfl, memfd_create};

    let make = |flags| memfd_create("deepwash-output", MemfdFlags::CLOEXEC | flags);
    let file = make(MemfdFlags::NOEXEC_SEAL).or_else(|_| make(MemfdFlags::empty()))?;
    fcntl_setfl(&file, OFlags::APPEND)?;
    let given = File::from(file);
    Ok(PrivateFile {
        kept: given.try_clone()?,
        given,
    })
}

#[cfg(not(target_os = "linux"))]
fn open_private_file() -> io::Result<PrivateFile> {
    use std::env;
    use std::process;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::SystemTime;

    static MADE_COUNT: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let name = format!(
        "deepwash-output-{}-{}-{}",
        process::id(),
        now.unwrap_or_default().as_nanos(),
        MADE_COUNT.fetch_add(1, Ordering::Relaxed)
    );
    open_a_file_that_removes_itself(&env::temp_dir().join(name))
}

#[cfg(target_os = "macos")]
#[allow(
    clippy::disallowed_methods,
    reason = "takes away the name of the file that it just made, so that nothing is left behind"
)]
fn open_a_file_that_removes_itself(path: &std::path::Path) -> io::Result<PrivateFile> {
    use std::os::unix::fs::OpenOptionsExt;

    let mut options = File::options();
    let options = options.read(true).append(true).create_new(true);
    let given = options.mode(0o600).open(path)?;
    std::fs::remove_file(path)?;
    Ok(PrivateFile {
        kept: given.try_clone()?,
        given,
    })
}

#[cfg(windows)]
fn open_a_file_that_removes_itself(path: &std::path::Path) -> io::Result<PrivateFile> {
    use std::os::windows::fs::OpenOptionsExt;

    use windows::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

    let mut options = File::options();
    let options = options.read(true).write(true).create_new(true);
    let kept = options
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(path)?;
    let given = File::options().append(true).open(path)?;
    Ok(PrivateFile { kept, given })
}
