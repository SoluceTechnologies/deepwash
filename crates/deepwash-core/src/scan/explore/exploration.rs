use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::tree::Tree;
use crate::platform::resolve_path;

pub struct Exploration {
    tree: Arc<Tree>,
}

impl Exploration {
    pub fn new(root: PathBuf) -> Self {
        Self::fill(Tree::new(root))
    }

    pub fn open(folder: &Path) -> io::Result<Self> {
        let root = resolve_path(folder)?;
        fs::read_dir(&root)?;
        Ok(Self::new(root))
    }

    pub(super) fn fill(tree: Tree) -> Self {
        Self {
            tree: Arc::new(tree),
        }
    }

    pub fn share_tree(&self) -> Arc<Tree> {
        Arc::clone(&self.tree)
    }
}
