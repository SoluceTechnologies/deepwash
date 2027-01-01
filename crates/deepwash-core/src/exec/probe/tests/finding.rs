use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::exec::probe::find::{NotFound, Surroundings, find_program};
use crate::platform::resolve_path;

const NAME: &str = "tool";

struct Folders {
    _sandbox: TempDir,
    root: PathBuf,
}

impl Folders {
    fn new() -> Self {
        let sandbox = TempDir::new().unwrap();
        let root = resolve_path(sandbox.path()).unwrap();
        Self {
            _sandbox: sandbox,
            root,
        }
    }

    fn add_program(&self, folder: &str) -> PathBuf {
        let folder = self.root.join(folder);
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join(NAME);
        fs::write(&program, "").unwrap();
        make_executable(&program);
        folder
    }
}

fn make_executable(program: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(windows)]
    let _ = program;
}

fn join(folders: &[&Path]) -> OsString {
    env::join_paths(folders).unwrap()
}

fn find(folders: &[&Path], examined: &Path, current: &Path) -> Option<PathBuf> {
    let surroundings = Surroundings::new(Some(examined), Some(current));
    find_program(NAME, &join(folders), &surroundings).ok()
}

#[test]
fn the_first_absolute_folder_that_holds_the_program_wins() {
    let folders = Folders::new();
    let (first, second) = (folders.add_program("first"), folders.add_program("second"));
    let empty = folders.root.join("empty");
    let elsewhere = folders.root.join("elsewhere");
    assert_eq!(
        find(&[&empty, &second, &first], &elsewhere, &elsewhere),
        Some(second.join(NAME))
    );
    assert_eq!(find(&[&empty], &elsewhere, &elsewhere), None);
}

#[test]
fn relative_folders_of_path_are_ignored() {
    let folders = Folders::new();
    let elsewhere = folders.root.join("elsewhere");
    let current = env::current_dir().unwrap();
    let source_folder = Path::new("src");
    let existing_file = "lib.rs";
    assert!(current.join(source_folder).join(existing_file).is_file());
    let surroundings = Surroundings::new(Some(&elsewhere), Some(&elsewhere));
    let nowhere = Err(NotFound::Nowhere);
    for relative in [source_folder, Path::new("./src")] {
        let path = join(&[relative]);
        assert_eq!(find_program(existing_file, &path, &surroundings), nowhere);
    }
    for here in [Path::new(""), Path::new(".")] {
        let path = join(&[here]);
        assert_eq!(find_program("Cargo.toml", &path, &surroundings), nowhere);
    }
}

#[test]
fn a_program_of_the_current_folder_is_ignored() {
    let folders = Folders::new();
    let (current, usual) = (folders.add_program("here"), folders.add_program("usual"));
    let elsewhere = folders.root.join("elsewhere");
    assert_eq!(
        find(&[&current, &usual], &elsewhere, &current),
        Some(usual.join(NAME))
    );
}

#[test]
fn a_program_that_is_only_in_the_current_folder_is_named() {
    let folders = Folders::new();
    let current = folders.add_program("here");
    let surroundings = Surroundings::new(None, Some(&current));
    let found = find_program(NAME, &join(&[&current]), &surroundings);
    assert_eq!(found, Err(NotFound::OnlyAt(current.join(NAME))));
}

#[test]
fn a_program_of_the_examined_repository_is_ignored() {
    let folders = Folders::new();
    let inside = folders.add_program("repository/tools/bin");
    let usual = folders.add_program("usual");
    let examined = folders.root.join("repository/packages/app");
    fs::create_dir_all(&examined).unwrap();
    fs::create_dir(folders.root.join("repository/.git")).unwrap();
    assert_eq!(
        find(&[&inside, &usual], &examined, &folders.root),
        Some(usual.join(NAME))
    );
}

#[cfg(unix)]
#[test]
fn a_link_to_a_program_of_the_examined_repository_is_ignored() {
    let folders = Folders::new();
    let inside = folders.add_program("repository/bin");
    let linked = folders.root.join("linked");
    fs::create_dir(&linked).unwrap();
    std::os::unix::fs::symlink(inside.join(NAME), linked.join(NAME)).unwrap();
    let examined = folders.root.join("repository");
    assert_eq!(find(&[&linked], &examined, &folders.root), None);
    let folder_link = folders.root.join("folder-link");
    std::os::unix::fs::symlink(&inside, &folder_link).unwrap();
    assert_eq!(find(&[&folder_link], &examined, &folders.root), None);
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_executed_is_not_the_program() {
    use std::os::unix::fs::PermissionsExt;

    let folders = Folders::new();
    let folder = folders.add_program("folder");
    fs::set_permissions(folder.join(NAME), fs::Permissions::from_mode(0o644)).unwrap();
    let elsewhere = folders.root.join("elsewhere");
    assert_eq!(find(&[&folder], &elsewhere, &elsewhere), None);
}

#[cfg(unix)]
#[test]
fn a_relative_folder_that_holds_a_real_program_is_ignored() {
    let folders = Folders::new();
    let program_folder = folders.add_program("usual");
    let elsewhere = folders.root.join("elsewhere");
    let depth = env::current_dir().unwrap().components().count() - 1;
    let relative = Path::new(&"../".repeat(depth)).join(program_folder.strip_prefix("/").unwrap());
    assert!(relative.join(NAME).is_file());
    assert_eq!(find(&[&relative], &elsewhere, &elsewhere), None);
}

#[test]
fn without_a_folder_the_repository_around_the_current_folder_is_excluded() {
    let folders = Folders::new();
    let inside = folders.add_program("repository/bin");
    let usual = folders.add_program("usual");
    let current = folders.root.join("repository/packages/app");
    fs::create_dir_all(&current).unwrap();
    fs::create_dir(folders.root.join("repository/.git")).unwrap();
    let surroundings = Surroundings::new(None, Some(&current));
    assert_eq!(
        find_program(NAME, &join(&[&inside, &usual]), &surroundings),
        Ok(usual.join(NAME))
    );
}

#[test]
fn a_current_folder_outside_every_repository_excludes_only_itself() {
    let folders = Folders::new();
    let usual = folders.add_program("usual");
    let surroundings = Surroundings::new(None, Some(&folders.root));
    assert_eq!(
        find_program(NAME, &join(&[&usual]), &surroundings),
        Ok(usual.join(NAME))
    );
}

#[cfg(unix)]
#[test]
fn a_program_is_trusted_only_when_every_one_in_a_whole_path_is() {
    use crate::exec::probe::find::is_every_program_trusted;

    let folders = Folders::new();
    let (system, project) = (
        folders.add_program("system"),
        folders.add_program("project"),
    );
    let empty = folders.root.join("empty");
    let elsewhere = folders.root.join("elsewhere");
    let surroundings = Surroundings::new(Some(&project), Some(&elsewhere));
    let is_trusted = |path: &[&Path]| is_every_program_trusted(NAME, &join(path), &surroundings);
    assert!(is_trusted(&[&empty, &system, &elsewhere]));
    assert!(!is_trusted(&[&system, &project]));
    assert!(!is_trusted(&[&system, Path::new("")]));
    assert!(!is_trusted(&[&system, Path::new("bin")]));
    assert!(!is_trusted(&[&project, &system]));
    assert!(!is_trusted(&[&project]));
    assert!(!is_trusted(&[&empty]));
    let relative = write_from_the_current_folder(&folders.add_program("other"));
    assert!(relative.is_relative() && relative.join(NAME).is_file());
    assert!(!is_trusted(&[&relative, &system]));
}

#[cfg(unix)]
fn write_from_the_current_folder(folder: &Path) -> PathBuf {
    let current = resolve_path(&env::current_dir().unwrap()).unwrap();
    let way_up = current.components().skip(1).map(|_| "..");
    let way_down = folder.strip_prefix("/").unwrap();
    way_up.collect::<PathBuf>().join(way_down)
}
