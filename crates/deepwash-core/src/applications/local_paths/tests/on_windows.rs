use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::platform::{Mounts, normalize_for_comparison, resolve_path};
use crate::safety::Reach;

const SHARE: &str = r"\\localhost\deepwash-made-up";

fn start(home: &Path) -> LocalPaths {
    LocalPaths::new(
        Mounts::load().unwrap(),
        home,
        Reach::everywhere_from(Path::new("/")),
    )
}

fn create_folder(sandbox: &TempDir) -> PathBuf {
    let folder = resolve_path(sandbox.path()).unwrap().join("folder");
    fs::create_dir(&folder).unwrap();
    folder
}

#[test]
fn a_path_in_the_literal_form_is_resolved_like_the_ordinary_one() {
    let sandbox = TempDir::new().unwrap();
    let folder = create_folder(&sandbox);
    let literal = fs::canonicalize(&folder).unwrap();
    assert!(literal.to_str().unwrap().starts_with(r"\\?\"));
    let local = start(&folder);
    for path in [&folder, &literal] {
        let real = local.resolve(path).unwrap();
        let (real, wanted) = (
            normalize_for_comparison(&real),
            normalize_for_comparison(&folder),
        );
        assert_eq!(real, wanted);
    }
}

#[test]
fn a_share_is_never_asked_unless_it_holds_the_home() {
    let file = Path::new(SHARE).join("folder");
    let literal = Path::new(r"\\?\UNC\localhost\deepwash-made-up\folder");
    let elsewhere = start(Path::new(r"C:\Users\lena"));
    for path in [&file, literal] {
        let answer = elsewhere.resolve(path);
        assert!(matches!(answer, Err(NotLocal::OnServer(_))), "{answer:?}");
    }
    let at_home = start(&Path::new(SHARE).join("lena"));
    let answer = at_home.resolve(&file);
    assert!(!matches!(answer, Err(NotLocal::OnServer(_))), "{answer:?}");
}

#[test]
fn a_junction_is_followed_to_its_folder() {
    let sandbox = TempDir::new().unwrap();
    let folder = create_folder(&sandbox);
    fs::write(folder.join("file"), "text").unwrap();
    let junction = folder.parent().unwrap().join("junction");
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&junction, &folder])
        .status()
        .unwrap();
    assert!(status.success());
    let real = start(&folder).resolve(&junction.join("file")).unwrap();
    assert_eq!(
        normalize_for_comparison(&real),
        normalize_for_comparison(&folder.join("file"))
    );
}
