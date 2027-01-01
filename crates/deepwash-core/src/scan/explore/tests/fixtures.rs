use std::path::Path;
use std::sync::Arc;

use crate::model::CancelToken;
use crate::platform::{Mount, Mounts};
use crate::scan::tests::fixtures::start_walker;
use crate::scan::{Exploration, Explored, FolderFacts, FolderId, Tree, Walker};

pub fn explore(root: &Path) -> (Arc<Tree>, Explored) {
    explore_with(&start_walker(), root)
}

pub fn explore_with(walker: &Walker, root: &Path) -> (Arc<Tree>, Explored) {
    explore_into(walker, Exploration::new(root.to_path_buf()))
}

pub fn explore_into(walker: &Walker, exploration: Exploration) -> (Arc<Tree>, Explored) {
    let tree = exploration.share_tree();
    let explored = walker.explore(exploration, &CancelToken::new());
    (tree, explored)
}

pub fn start_walker_beside(mount_points: &[(&Path, bool)]) -> Walker {
    let mounts = mount_beside(mount_points);
    Walker::new(Some(4), Arc::new(mounts)).unwrap()
}

pub fn mount_beside(mount_points: &[(&Path, bool)]) -> Mounts {
    let mounted = mount_points
        .iter()
        .map(|(path, is_remote)| match is_remote {
            true => Mount::on_a_server(path),
            false => Mount::on_a_local_disk(path),
        });
    let mounts = [Mount::on_a_local_disk("/")].into_iter().chain(mounted);
    Mounts::from_entries(mounts.collect()).unwrap()
}

pub fn find_folder(tree: &Tree, relative_path: &str) -> FolderId {
    relative_path.split('/').fold(tree.root(), |parent, name| {
        let expected = tree.find_path(parent).join(name);
        let mut subfolders = tree.list_subfolders(parent).into_iter();
        subfolders
            .find(|subfolder| tree.find_path(*subfolder) == expected)
            .unwrap_or_else(|| panic!("{} is not in the tree", expected.display()))
    })
}

pub fn read_folder(tree: &Tree, relative_path: &str) -> FolderFacts {
    tree.read(find_folder(tree, relative_path))
}
