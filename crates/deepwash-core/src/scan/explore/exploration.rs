use std::path::PathBuf;
use std::sync::Arc;

use super::tree::Tree;

pub struct Exploration {
    tree: Arc<Tree>,
}

impl Exploration {
    pub fn new(root: PathBuf) -> Self {
        Self::fill(Tree::new(root))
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
