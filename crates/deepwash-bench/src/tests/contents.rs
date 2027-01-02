use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::tree_entries::collect_entries;
use crate::TemporaryTree;

#[test]
fn tree_contains_required_cases() {
    let tree = TemporaryTree::generate(2000, 5).unwrap();
    assert_each_ecosystem_has_marker_and_artifact(&tree);
    assert_dist_is_offered_only_when_ignored(&tree);
    assert_source_build_folder_and_editor_extension_are_traps(&tree);
    assert_install_records_are_newest(&tree);
    assert_build_output_is_ignored_by_git(&tree);

    let truth = &tree.truth;
    for path in truth.artifacts.iter().chain(&truth.traps) {
        assert!(tree.root().join(path).is_dir(), "{path:?}");
    }
    assert!(truth.artifacts.is_sorted() && truth.traps.is_sorted());
}

fn is_artifact(tree: &TemporaryTree, path: &str) -> bool {
    tree.truth.artifacts.contains(&PathBuf::from(path))
}

fn is_trap(tree: &TemporaryTree, path: &str) -> bool {
    tree.truth.traps.contains(&PathBuf::from(path))
}

fn read_git_index(tree: &TemporaryTree, project: &str) -> String {
    let bytes = fs::read(tree.root().join(project).join(".git/index")).unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn assert_each_ecosystem_has_marker_and_artifact(tree: &TemporaryTree) {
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
        assert!(tree.root().join(marker).is_file(), "{marker}");
        assert!(
            is_artifact(tree, artifact) && tree.root().join(artifact).is_dir(),
            "{artifact}"
        );
    }
}

fn assert_dist_is_offered_only_when_ignored(tree: &TemporaryTree) {
    assert!(is_artifact(tree, "Projects/web-app/dist"));
    assert!(!read_git_index(tree, "Projects/web-app").contains("dist/"));
    assert!(is_trap(tree, "Projects/ui-lib/dist"));
    assert!(read_git_index(tree, "Projects/ui-lib").contains("dist/index.js"));
}

fn assert_source_build_folder_and_editor_extension_are_traps(tree: &TemporaryTree) {
    assert!(is_trap(tree, "Projects/ui-lib/src/build"));
    assert!(is_trap(
        tree,
        ".vscode/extensions/acme.helper-1.2.0/node_modules"
    ));
}

fn assert_install_records_are_newest(tree: &TemporaryTree) {
    let entries = tree.list_entries();
    for project in ["Projects/web-app", "Projects/ui-lib"] {
        assert!(
            tree.root()
                .join(project)
                .join("package-lock.json")
                .is_file()
        );
        let modules = Path::new(project).join("node_modules");
        let record = modules.join(".package-lock.json");
        let installed_at = entries[&record].1;
        for (path, (file_type, modified)) in &entries {
            if file_type.is_file() && path.starts_with(&modules) && *path != record {
                assert!(*modified < installed_at, "{path:?}");
            }
        }
    }
}

fn assert_build_output_is_ignored_by_git(tree: &TemporaryTree) {
    for (project, ignore_rules, tracked, untracked) in [
        (
            "Projects/android-app",
            "build/\n.gradle/\n",
            "build.gradle",
            ["build/outputs", "checksums.lock"],
        ),
        (
            "Projects/data-science",
            ".venv/\n__pycache__/\n",
            "app/main.py",
            ["pyvenv.cfg", ".pyc"],
        ),
    ] {
        let written_rules = fs::read_to_string(tree.root().join(project).join(".gitignore"));
        assert_eq!(written_rules.unwrap(), ignore_rules);
        let index = read_git_index(tree, project);
        assert!(index.contains(tracked));
        assert!(untracked.iter().all(|name| !index.contains(name)));
    }
}

#[test]
fn a_larger_tree_has_more_projects() {
    let small = TemporaryTree::generate(2000, 6).unwrap();
    let large = TemporaryTree::generate(45_000, 6).unwrap();
    assert!(large.truth.artifacts.len() > small.truth.artifacts.len());
    assert_eq!(large.truth.artifacts.len(), 3 * small.truth.artifacts.len());
    let extension_traps = 1;
    assert_eq!(large.truth.traps.len(), extension_traps + 3 * 2);
    for name in ["web-app", "web-app-0001", "web-app-0002"] {
        let modules = PathBuf::from(format!("Projects/{name}/node_modules"));
        assert!(large.truth.artifacts.contains(&modules), "{name}");
        let mut inside = BTreeMap::new();
        collect_entries(&large.root().join(&modules), large.root(), &mut inside);
        assert!(
            inside.len() > 1000,
            "{name} lacks its share of bulk files: {}",
            inside.len()
        );
    }
    for path in large.truth.artifacts.iter().chain(&large.truth.traps) {
        assert!(large.root().join(path).is_dir(), "{path:?}");
    }
    assert!(large.truth.artifacts.is_sorted() && large.truth.traps.is_sorted());
}

#[cfg(unix)]
#[test]
fn tree_contains_unix_cases() {
    use crate::layout::{OUTSIDE_LINK, UNREADABLE_FOLDER};
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let tree = TemporaryTree::generate(2000, 5).unwrap();
    let root = tree.root();

    assert_eq!(
        fs::read_link(root.join(OUTSIDE_LINK)).unwrap(),
        Path::new("/usr")
    );
    let mode = fs::metadata(root.join(UNREADABLE_FOLDER))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0);
    let has_hard_link = tree.list_entries().iter().any(|(path, (file_type, _))| {
        file_type.is_file() && fs::metadata(root.join(path)).unwrap().nlink() > 1
    });
    assert!(has_hard_link);
}
