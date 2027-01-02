use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::process::Stdio;

const LONGEST_END: u64 = 4_000;
const LARGEST_OUTPUT: u64 = 16_000_000;

pub(super) struct Output(File);

impl Output {
    pub fn open() -> io::Result<Self> {
        open_private_file().map(Self)
    }

    pub fn share(&self) -> io::Result<Stdio> {
        self.0.try_clone().map(Stdio::from)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "empties a file without a name that exec made itself, so that a program that writes without end fills nothing"
    )]
    pub fn forget_what_is_too_long(&self) {
        let is_too_long = |length: u64| length > LARGEST_OUTPUT;
        if self.0.metadata().is_ok_and(|file| is_too_long(file.len())) {
            let _ = self.0.set_len(0);
        }
    }

    pub fn read_the_end(mut self) -> String {
        self.try_to_read_the_end().unwrap_or_default()
    }

    fn try_to_read_the_end(&mut self) -> io::Result<String> {
        let length = self.0.metadata()?.len();
        let start = length.saturating_sub(LONGEST_END);
        self.0.seek(SeekFrom::Start(start))?;
        let mut end = Vec::new();
        self.0.by_ref().take(LONGEST_END).read_to_end(&mut end)?;
        Ok(String::from_utf8_lossy(&end).into_owned())
    }
}

#[cfg(target_os = "linux")]
fn open_private_file() -> io::Result<File> {
    use rustix::fs::{MemfdFlags, OFlags, fcntl_setfl, memfd_create};

    let file = memfd_create("deepwash-output", MemfdFlags::CLOEXEC)?;
    fcntl_setfl(&file, OFlags::APPEND)?;
    Ok(file.into())
}

#[cfg(not(target_os = "linux"))]
fn open_private_file() -> io::Result<File> {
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
fn open_a_file_that_removes_itself(path: &std::path::Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    let mut options = File::options();
    let options = options.read(true).append(true).create_new(true);
    let file = options.mode(0o600).open(path)?;
    std::fs::remove_file(path)?;
    Ok(file)
}

#[cfg(windows)]
fn open_a_file_that_removes_itself(path: &std::path::Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;

    use windows::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

    let mut options = File::options();
    let options = options.read(true).append(true).create_new(true);
    options.custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0).open(path)
}
