use std::io;
use std::path::Path;

use rayon::ThreadPool;

use super::entry::FolderEntry;
use super::tree::Tree;
use super::walk::explore;
use crate::model::CancelToken;
use crate::platform::{Kind, Mounts, metadata};

pub fn look_at(
    pool: &ThreadPool,
    mounts: &Mounts,
    path: &Path,
    cancel: &CancelToken,
) -> io::Result<FolderEntry> {
    let shown = metadata(path)?;
    let name = path.file_name().unwrap_or_default();
    if shown.kind != Kind::Dir {
        return Ok(FolderEntry::describe_alone(name, &shown));
    }
    let tree = Tree::new(path.to_path_buf());
    explore(pool, mounts, &tree, cancel);
    let facts = tree.read(tree.root());
    let entry = FolderEntry::describe_folder(name, tree.root(), facts, Some(&shown));
    Ok(entry)
}
