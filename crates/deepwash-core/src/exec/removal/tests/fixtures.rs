use std::fs::{self, File};
use std::path::{Path, PathBuf};

use crate::exec::removal::{RemovalError, remove_path};
use crate::model::Method;
use crate::safety::Cleared;
use crate::safety::tests::fixtures::{TemporaryHome, with_method};

pub struct Nesting {
    pub levels: usize,
    pub name: String,
    pub deepest_file: &'static str,
}

impl Nesting {
    pub fn very_deep() -> Self {
        Self {
            levels: 5_000,
            name: "d".into(),
            deepest_file: "last",
        }
    }
}

pub const TARGET: &str = "projects/app/target";

pub struct Project {
    pub home: TemporaryHome,
    pub target: PathBuf,
}

impl Project {
    pub fn new() -> Self {
        let home = TemporaryHome::new();
        home.create_file("projects/app/src/main.rs");
        home.create_file("projects/app/target-of-another-tool/file");
        home.create_file("projects/app/target/debug/deps/app.o");
        home.create_file("projects/app/target/debug/app");
        home.create_file("projects/app/target/release/app");
        home.create_folder("projects/app/target/empty");
        let target = home.path(TARGET);
        Self { home, target }
    }

    pub fn clear(&self, path: &Path, method: Method) -> Cleared {
        let item = with_method(self.home.describe(path), method);
        self.home.open_gate().check(&item).unwrap()
    }

    pub fn clear_target(&self) -> Cleared {
        self.clear(&self.target, Method::Delete)
    }

    pub fn remove_target(&self) -> Result<(), RemovalError> {
        remove_path(self.clear_target())
    }

    pub fn assert_neighbours_are_intact(&self) {
        for neighbour in ["src/main.rs", "target-of-another-tool/file"] {
            let file = self.home.path("projects/app").join(neighbour);
            assert_eq!(fs::read_to_string(&file).unwrap(), "content");
        }
    }
}

pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

pub fn count_entries(folder: &Path) -> usize {
    fs::read_dir(folder).unwrap().count()
}

#[cfg(unix)]
pub fn create_nested_folders(start: &Path, nesting: &Nesting) {
    use rustix::fs::{Mode, OFlags, mkdirat, openat};

    let mut folder = File::open(start).unwrap();
    let create_file = |folder: &File, name: &str| {
        let flags = OFlags::CREATE | OFlags::WRONLY;
        drop(openat(folder, name, flags, Mode::RUSR).unwrap());
    };
    for _ in 0..nesting.levels {
        mkdirat(&folder, &nesting.name, Mode::RWXU).unwrap();
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        folder = openat(&folder, &nesting.name, flags, Mode::empty())
            .unwrap()
            .into();
        create_file(&folder, "file");
    }
    create_file(&folder, nesting.deepest_file);
}

#[cfg(windows)]
pub fn create_nested_folders(start: &Path, nesting: &Nesting) {
    let mut folder = fs::canonicalize(start).unwrap();
    for _ in 0..nesting.levels {
        folder.push(&nesting.name);
        fs::create_dir(&folder).unwrap();
        File::create(folder.join("file")).unwrap();
    }
    File::create(folder.join(nesting.deepest_file)).unwrap();
}
