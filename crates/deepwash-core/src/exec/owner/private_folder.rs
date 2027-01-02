use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

static MADE_COUNT: AtomicU64 = AtomicU64::new(0);
const LARGEST_ANSWER: u64 = 16_000_000;
const SHARED_FOLDER_OF_UNIX: &str = "/tmp";

pub(super) struct PrivateFolder(PathBuf);

impl PrivateFolder {
    pub fn make(is_administrator: bool) -> io::Result<Self> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let name = format!(
            "deepwash-question-{}-{}-{}",
            process::id(),
            now.unwrap_or_default().as_nanos(),
            MADE_COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let holder = if is_administrator && cfg!(unix) {
            PathBuf::from(SHARED_FOLDER_OF_UNIX)
        } else {
            env::temp_dir()
        };
        let folder = holder.join(name);
        make_for_this_account_only(&folder)?;
        Ok(Self(folder))
    }

    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let file = match File::open(self.0.join(name)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        let mut content = Vec::new();
        let read = file.take(LARGEST_ANSWER).read_to_end(&mut content);
        read.map(|_| Some(content))
            .map_err(|error| error.to_string())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PrivateFolder {
    #[allow(
        clippy::disallowed_methods,
        reason = "removes the folder that exec made itself for the log and the cache of one question"
    )]
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn make_for_this_account_only(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;

    fs::DirBuilder::new().mode(0o700).create(folder)
}

#[cfg(windows)]
fn make_for_this_account_only(folder: &Path) -> io::Result<()> {
    fs::create_dir(folder)
}
