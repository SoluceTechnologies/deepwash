//! Builds a fake home folder with known contents, to test and benchmark
//! the folder walker and `purge`.

#[cfg(unix)]
use std::collections::HashSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Smallest `TreeSpec::files`: the required cases need fewer regular files.
pub const MIN_FILES: u64 = 100;

/// What to generate. The same spec always gives the same tree.
pub struct TreeSpec {
    /// Exact number of regular files (each name of a hard link counts).
    pub files: u64,
    pub seed: u64,
}

/// What is known about a generated tree. Paths are relative to its root, sorted.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Truth {
    /// Readable files, folders and links below the root.
    pub entries: u64,
    /// Bytes allocated to those entries, each file identity counted once.
    pub allocated_bytes: u64,
    /// Folders `purge` must offer.
    pub artifacts: Vec<PathBuf>,
    /// Folders `purge` must never offer.
    pub traps: Vec<PathBuf>,
}

const UNREADABLE: &str = "Documents/private";
#[cfg(unix)]
const OUTSIDE_LINK: &str = "Projects/cli-tool/sysroot";

const ARTIFACTS: &[&str] = &[
    "Projects/android-app/.gradle",
    "Projects/android-app/build",
    "Projects/cli-tool/target",
    "Projects/data-science/.venv",
    "Projects/data-science/app/__pycache__",
    "Projects/ui-lib/node_modules",
    "Projects/web-app/dist",
    "Projects/web-app/node_modules",
];

const TRAPS: &[&str] = &[
    ".vscode/extensions/acme.helper-1.2.0/node_modules",
    "Projects/ui-lib/dist",
    "Projects/ui-lib/src/build",
];

/// Folders that get a Git index. `ui-lib` commits its `dist`, `web-app` ignores it.
const REPOSITORIES: [&str; 2] = ["Projects/ui-lib", "Projects/web-app"];

#[rustfmt::skip]
const FIXED_FILES: &[(&str, &str)] = &[
    ("Projects/web-app/package.json", "{\"name\": \"web-app\"}\n"),
    ("Projects/web-app/package-lock.json", "{\"lockfileVersion\": 3}\n"),
    ("Projects/web-app/.gitignore", "node_modules/\ndist/\n"),
    ("Projects/web-app/src/main.js", "import left from 'left';\n"),
    ("Projects/web-app/node_modules/left/package.json", "{\"name\": \"left\"}\n"),
    ("Projects/web-app/dist/bundle.js", "console.log('bundle');\n"),
    ("Projects/ui-lib/package.json", "{\"name\": \"ui-lib\"}\n"),
    ("Projects/ui-lib/.gitignore", "node_modules/\n"),
    ("Projects/ui-lib/src/index.js", "export * from './build/config.js';\n"),
    ("Projects/ui-lib/src/build/config.js", "export const minify = true;\n"),
    ("Projects/ui-lib/dist/index.js", "export const published = true;\n"),
    ("Projects/ui-lib/node_modules/right/package.json", "{\"name\": \"right\"}\n"),
    ("Projects/cli-tool/Cargo.toml", "[package]\nname = \"cli-tool\"\n"),
    ("Projects/cli-tool/src/main.rs", "fn main() {}\n"),
    ("Projects/cli-tool/target/CACHEDIR.TAG", "Signature: 8a477f597d28d172789f06886806bc55\n"),
    ("Projects/data-science/pyproject.toml", "[project]\nname = \"data-science\"\n"),
    ("Projects/data-science/app/main.py", "print('hello')\n"),
    ("Projects/data-science/app/__pycache__/main.cpython-312.pyc", "bytecode\n"),
    ("Projects/data-science/.venv/pyvenv.cfg", "home = /usr/bin\n"),
    ("Projects/android-app/settings.gradle", "rootProject.name = 'android-app'\n"),
    ("Projects/android-app/build.gradle", "plugins { id 'java' }\n"),
    ("Projects/android-app/src/main/java/Main.java", "class Main {}\n"),
    ("Projects/android-app/build/outputs/app.jar", "jar\n"),
    ("Projects/android-app/.gradle/8.9/checksums.lock", "lock\n"),
    (".vscode/extensions/acme.helper-1.2.0/package.json", "{\"name\": \"helper\"}\n"),
    (".vscode/extensions/acme.helper-1.2.0/extension.js", "exports.activate = () => {};\n"),
    (".vscode/extensions/acme.helper-1.2.0/node_modules/dep/package.json", "{\"name\": \"dep\"}\n"),
    (".npm/_cacache/content-v2/left.tgz", "tarball\n"),
    (".cache/pip/http/response", "cached\n"),
    ("Documents/notes.txt", "notes\n"),
    ("Documents/private/secret.txt", "secret\n"),
];

/// Where the remaining files go: folder, extension, share out of 100.
const BULK: &[(&str, &str, u64)] = &[
    ("Projects/web-app/node_modules", "js", 30),
    ("Projects/ui-lib/node_modules", "js", 10),
    ("Projects/cli-tool/target/debug/deps", "o", 10),
    (
        "Projects/data-science/.venv/lib/python3.12/site-packages",
        "py",
        10,
    ),
    ("Projects/android-app/build/intermediates", "class", 8),
    (".npm/_cacache/index-v5", "json", 8),
    (".cache/thumbnails", "png", 6),
    ("Projects/cli-tool/src", "rs", 5),
    ("Projects/data-science/app", "py", 5),
    ("Projects/android-app/src/main/java", "java", 4),
    ("Documents", "md", 4),
];

/// Fills `root`, which must be missing or empty. Nothing outside it is written.
pub fn generate(root: &Path, spec: &TreeSpec) -> io::Result<Truth> {
    if spec.files < MIN_FILES {
        let message = format!("files must be at least {MIN_FILES}");
        return Err(io::Error::new(ErrorKind::InvalidInput, message));
    }
    let root = &std::path::absolute(root)?;
    fs::create_dir_all(root)?;
    if fs::read_dir(root)?.next().is_some() {
        let message = format!("{} is not empty", root.display());
        return Err(io::Error::new(ErrorKind::DirectoryNotEmpty, message));
    }

    for (path, contents) in FIXED_FILES {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("fixed files are below the root"))?;
        fs::write(path, contents)?;
    }
    for repository in REPOSITORIES {
        git::index(&root.join(repository))?;
    }
    fs::hard_link(
        root.join(".npm/_cacache/content-v2/left.tgz"),
        root.join("Projects/web-app/node_modules/left/left.tgz"),
    )?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("/usr", root.join(OUTSIDE_LINK))?;

    // Git decides how many files it writes, so count rather than assume.
    let fixed = Walk::run(root, root, spec.seed)?.files;
    let bulk = spec
        .files
        .checked_sub(fixed)
        .ok_or_else(|| io::Error::other(format!("MIN_FILES is below the {fixed} fixed files")))?;
    write_bulk(root, bulk, spec.seed)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = root.join(UNREADABLE);
        // Its contents need their dates before the folder is closed.
        Walk::run(root, &locked, spec.seed)?;
        fs::set_permissions(locked, fs::Permissions::from_mode(0o000))?;
    }

    let walk = Walk::run(root, root, spec.seed)?;
    stamp(root, date(spec.seed, Path::new("")))?;
    Ok(Truth {
        entries: walk.entries,
        allocated_bytes: walk.allocated_bytes,
        artifacts: ARTIFACTS.iter().map(PathBuf::from).collect(),
        traps: TRAPS.iter().map(PathBuf::from).collect(),
    })
}

/// Writes `count` small files, at most 32 to a folder.
fn write_bulk(root: &Path, count: u64, seed: u64) -> io::Result<()> {
    let text = b"the quick brown fox jumps over the lazy dog\n".repeat(1500);
    let mut state = seed;
    let mut random = move || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(state)
    };
    let shares: u64 = BULK.iter().map(|(_, _, share)| share).sum();
    let mut written = [0u64; BULK.len()];
    for _ in 0..count {
        let mut pick = random() % shares;
        let mut bucket = 0;
        while pick >= BULK[bucket].2 {
            pick -= BULK[bucket].2;
            bucket += 1;
        }
        let (base, extension, _) = BULK[bucket];
        let n = written[bucket];
        written[bucket] += 1;

        let folder = root.join(format!("{base}/m{:04x}/{:02x}", n / 32 / 64, n / 32 % 64));
        if n % 32 == 0 {
            fs::create_dir_all(&folder)?;
        }
        // Mostly under 4 KB, one in 200 between 8 and 64 KB.
        let size = if random() % 200 == 0 {
            8192 + random() % 57_344
        } else {
            1 + random() % 3500
        };
        let path = folder.join(format!("f{:02}.{extension}", n % 32));
        fs::write(path, &text[..size as usize])?;
    }
    Ok(())
}

/// The finalizer of splitmix64.
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A modification time in 2023 or 2024 (seconds since 1970) that depends only
/// on the seed and the path, not on the order of the walk.
fn date(seed: u64, relative: &Path) -> u64 {
    let hash = relative
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(mix(seed), |hash, &byte| mix(hash ^ u64::from(byte)));
    1_672_531_200 + hash % (2 * 365 * 86_400)
}

/// Sets the modification time of `path` itself, even if it is a link.
#[cfg(unix)]
fn stamp(path: &Path, seconds: u64) -> io::Result<()> {
    use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, utimensat};
    let time = Timespec {
        tv_sec: seconds as _,
        tv_nsec: 0,
    };
    let times = Timestamps {
        last_access: time,
        last_modification: time,
    };
    Ok(utimensat(CWD, path, &times, AtFlags::SYMLINK_NOFOLLOW)?)
}

#[cfg(windows)]
fn stamp(path: &Path, seconds: u64) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::{Duration, UNIX_EPOCH};
    const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
    // Needed to open a folder, and to open a link rather than its target.
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let time = UNIX_EPOCH + Duration::from_secs(seconds);
    fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?
        .set_times(fs::FileTimes::new().set_accessed(time).set_modified(time))
}

/// A single-threaded walk of the finished tree. It dates every entry and
/// measures what is there, independently of how it was written and of the
/// walker that is tested against these figures.
struct Walk<'a> {
    root: &'a Path,
    seed: u64,
    entries: u64,
    files: u64,
    allocated_bytes: u64,
    /// Device and inode of the files with several names already counted.
    #[cfg(unix)]
    linked: HashSet<(u64, u64)>,
}

impl<'a> Walk<'a> {
    /// Walks what is below `dir`, a folder of `root`.
    fn run(root: &'a Path, dir: &Path, seed: u64) -> io::Result<Self> {
        let mut walk = Walk {
            root,
            seed,
            entries: 0,
            files: 0,
            allocated_bytes: 0,
            #[cfg(unix)]
            linked: HashSet::new(),
        };
        walk.visit(dir)?;
        Ok(walk)
    }

    fn visit(&mut self, dir: &Path) -> io::Result<()> {
        let listing = match fs::read_dir(dir) {
            // The unreadable folder: counted by its parent, contents left out.
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Ok(()),
            listing => listing?,
        };
        for entry in listing {
            let entry = entry?;
            let path = entry.path();
            // Does not follow links.
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.is_dir() {
                self.visit(&path)?;
            }
            let relative = path.strip_prefix(self.root).map_err(io::Error::other)?;
            stamp(&path, date(self.seed, relative))?;
            self.entries += 1;
            self.files += u64::from(metadata.is_file());
            self.add_size(&metadata);
        }
        Ok(())
    }

    #[cfg(unix)]
    fn add_size(&mut self, metadata: &fs::Metadata) {
        use std::os::unix::fs::MetadataExt;
        if metadata.is_dir()
            || metadata.nlink() == 1
            || self.linked.insert((metadata.dev(), metadata.ino()))
        {
            self.allocated_bytes += metadata.blocks() * 512;
        }
    }

    /// Windows: the sum of file lengths, not of allocated bytes, and a hard
    /// linked file counts once per name. A later task reconciles this.
    #[cfg(not(unix))]
    fn add_size(&mut self, metadata: &fs::Metadata) {
        if metadata.is_file() {
            self.allocated_bytes += metadata.len();
        }
    }
}

/// The one place that starts a process: tracked and ignored folders need a real
/// Git index. This crate is not published and never ships to users.
#[allow(clippy::disallowed_methods)]
mod git {
    use std::io;
    use std::path::Path;
    use std::process::Command;

    /// Creates a repository in `folder` and adds its files, without a commit.
    pub fn index(folder: &Path) -> io::Result<()> {
        run(
            folder,
            &["init", "-q", "--template=", "--initial-branch=main"],
        )?;
        // Naming both folders stops Git from looking for a parent repository.
        run(folder, &["--git-dir=.git", "--work-tree=.", "add", "--all"])
    }

    /// Runs Git in `folder`, blind to the user's and the system's settings.
    fn run(folder: &Path, args: &[&str]) -> io::Result<()> {
        let nothing = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let mut command = Command::new("git");
        command.current_dir(folder);
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"GIT_") {
                command.env_remove(name);
            }
        }
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", nothing)
            .env("GIT_ATTR_NOSYSTEM", "1");
        // These have defaults in the home folder, even without a configuration.
        for key in ["core.excludesFile", "core.attributesFile", "core.hooksPath"] {
            command.arg("-c").arg(format!("{key}={nothing}"));
        }
        command.args(["-c", "core.autocrlf=false"]);
        let status = command.args(args).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("git {args:?} failed: {status}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::fs;
    use std::io::ErrorKind;
    use std::time::{Duration, SystemTime};
    use tempfile::TempDir;

    /// A generated tree, made readable again on drop so it can be removed.
    struct Tree {
        dir: TempDir,
        truth: Truth,
    }

    impl Tree {
        fn new(files: u64, seed: u64) -> Self {
            let dir = TempDir::new().unwrap();
            let truth = generate(dir.path(), &TreeSpec { files, seed }).unwrap();
            Tree { dir, truth }
        }

        fn root(&self) -> &Path {
            self.dir.path()
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let locked = self.root().join(UNREADABLE);
                let _ = fs::set_permissions(locked, fs::Permissions::from_mode(0o755));
            }
        }
    }

    /// Every entry below `dir`, links not followed, with its modification time.
    fn list(dir: &Path, root: &Path, out: &mut BTreeMap<PathBuf, (fs::FileType, SystemTime)>) {
        let entries = match fs::read_dir(dir) {
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return,
            entries => entries.unwrap(),
        };
        for entry in entries {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            out.insert(relative, (meta.file_type(), meta.modified().unwrap()));
            if meta.is_dir() {
                list(&path, root, out);
            }
        }
    }

    fn entries(tree: &Tree) -> BTreeMap<PathBuf, (fs::FileType, SystemTime)> {
        let mut out = BTreeMap::new();
        list(tree.root(), tree.root(), &mut out);
        out
    }

    #[test]
    fn same_seed_gives_same_tree() {
        let (a, b) = (Tree::new(2000, 7), Tree::new(2000, 7));
        assert_eq!(a.truth, b.truth);
        assert_eq!(entries(&a), entries(&b));
        assert_ne!(entries(&a), entries(&Tree::new(2000, 8)));
    }

    #[test]
    fn modification_times_are_past_dates() {
        let limit = SystemTime::now() - Duration::from_secs(30 * 86_400);
        for (path, (_, modified)) in entries(&Tree::new(MIN_FILES, 1)) {
            assert!(modified < limit, "{path:?} is recent");
        }
    }

    #[test]
    fn file_count_is_exact() {
        for files in [MIN_FILES, 3000] {
            let tree = Tree::new(files, 3);
            let listed = entries(&tree).values().filter(|(t, _)| t.is_file()).count() as u64;
            // The listing cannot see the one file in the unreadable folder.
            let hidden =
                u64::from(cfg!(unix) && fs::read_dir(tree.root().join(UNREADABLE)).is_err());
            assert_eq!(listed + hidden, files);
        }
    }

    #[test]
    fn totals_cover_readable_entries() {
        let tree = Tree::new(2000, 4);
        let all = entries(&tree);
        assert_eq!(tree.truth.entries, all.len() as u64);
        assert!(tree.truth.allocated_bytes >= 2000);
    }

    #[test]
    fn tree_contains_required_cases() {
        let tree = Tree::new(2000, 5);
        let (root, truth) = (tree.root(), &tree.truth);
        let offered = |p: &str| truth.artifacts.contains(&PathBuf::from(p));
        let trap = |p: &str| truth.traps.contains(&PathBuf::from(p));

        // Node, Rust, Python and Gradle projects, each with its marker.
        for (marker, artifact) in [
            (
                "Projects/web-app/package.json",
                "Projects/web-app/node_modules",
            ),
            ("Projects/cli-tool/Cargo.toml", "Projects/cli-tool/target"),
            (
                "Projects/data-science/.venv/pyvenv.cfg",
                "Projects/data-science/.venv",
            ),
            (
                "Projects/android-app/build.gradle",
                "Projects/android-app/build",
            ),
        ] {
            assert!(root.join(marker).is_file(), "{marker}");
            assert!(
                offered(artifact) && root.join(artifact).is_dir(),
                "{artifact}"
            );
        }

        // An ignored `dist` is offered, a tracked one never is.
        let index = |repo: &str| {
            let bytes = fs::read(root.join(repo).join(".git/index")).unwrap();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        assert!(offered("Projects/web-app/dist"));
        assert!(!index("Projects/web-app").contains("dist/"));
        assert!(trap("Projects/ui-lib/dist"));
        assert!(index("Projects/ui-lib").contains("dist/index.js"));

        assert!(trap("Projects/ui-lib/src/build"));
        assert!(trap(".vscode/extensions/acme.helper-1.2.0/node_modules"));

        for path in truth.artifacts.iter().chain(&truth.traps) {
            assert!(root.join(path).is_dir(), "{path:?}");
        }
        assert!(truth.artifacts.is_sorted() && truth.traps.is_sorted());
    }

    #[cfg(unix)]
    #[test]
    fn tree_contains_unix_cases() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let tree = Tree::new(2000, 5);
        let root = tree.root();

        assert_eq!(
            fs::read_link(root.join(OUTSIDE_LINK)).unwrap(),
            Path::new("/usr")
        );
        let mode = fs::metadata(root.join(UNREADABLE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0);
        let hardlinked = entries(&tree).iter().any(|(path, (kind, _))| {
            kind.is_file() && fs::metadata(root.join(path)).unwrap().nlink() > 1
        });
        assert!(hardlinked);
    }

    #[test]
    fn too_few_files_is_an_error_that_states_the_minimum() {
        let dir = TempDir::new().unwrap();
        let spec = TreeSpec {
            files: MIN_FILES - 1,
            seed: 1,
        };
        let error = generate(dir.path(), &spec).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        assert!(error.to_string().contains(&MIN_FILES.to_string()));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_folder_that_is_not_empty_is_refused() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("mine"), "keep").unwrap();
        let spec = TreeSpec {
            files: MIN_FILES,
            seed: 1,
        };
        let error = generate(dir.path(), &spec).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DirectoryNotEmpty);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
