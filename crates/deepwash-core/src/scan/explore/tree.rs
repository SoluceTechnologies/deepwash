use std::ffi::OsStr;
use std::iter::successors;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use super::node::{FolderFacts, FolderId, FolderState, Node, Note, OwnTotals};
use crate::model::{FileIdentity, Size};

pub const FOLDERS_IN_A_BLOCK: usize = 4096;
const MOST_BLOCKS: usize = 16_384;
const ROOT: FolderId = FolderId(0);
const NO_FOLDER: u32 = ROOT.0;

type Block = Box<[OnceLock<Node>]>;

pub struct Tree {
    blocks: Box<[OnceLock<Block>]>,
    used_numbers: AtomicU32,
}

impl Tree {
    pub(super) fn new(root: PathBuf) -> Self {
        Self::with_blocks(root, MOST_BLOCKS)
    }

    pub(super) fn with_blocks(root: PathBuf, block_count: usize) -> Self {
        let tree = Self {
            blocks: (0..block_count).map(|_| OnceLock::new()).collect(),
            used_numbers: AtomicU32::new(0),
        };
        tree.add(Node::new(root.into_os_string(), None, 0));
        tree
    }

    pub fn root(&self) -> FolderId {
        ROOT
    }

    pub fn read(&self, folder: FolderId) -> FolderFacts {
        self.find(folder).map_or(
            FolderFacts {
                size: Size::Unknown,
                files: 0,
                newest: None,
                state: FolderState::Unreadable,
                holds_shared_files: false,
                imprint: 0,
            },
            Node::read,
        )
    }

    pub fn list_subfolders(&self, folder: FolderId) -> Vec<FolderId> {
        let first = self.find(folder).and_then(|node| {
            let first = node.first_subfolder.load(Ordering::Acquire);
            find_listed(first)
        });
        successors(first, |subfolder| {
            find_listed(self.find(*subfolder)?.next_sibling).filter(|next| next.0 < subfolder.0)
        })
        .collect()
    }

    pub fn find_path(&self, folder: FolderId) -> PathBuf {
        let mut names: Vec<&OsStr> = self.go_up(folder).map(|node| &*node.name).collect();
        names.reverse();
        names.into_iter().collect()
    }

    pub fn find_name(&self, folder: FolderId) -> Option<&OsStr> {
        self.find(folder).map(|node| &*node.name)
    }

    pub(super) fn is_same(&self, folder: FolderId, identity: &FileIdentity) -> bool {
        self.find(folder).is_some_and(|node| node.is_same(identity))
    }

    pub(super) fn find_exactly(&self, path: &Path) -> Option<FolderId> {
        let nearest = self.find_nearest(path);
        (self.find_path(nearest) == path).then_some(nearest)
    }

    pub fn find_nearest(&self, path: &Path) -> FolderId {
        let inside = path.strip_prefix(self.find_path(ROOT));
        let names = inside.unwrap_or(Path::new("")).components();
        let mut nearest = ROOT;
        for name in names {
            let mut subfolders = self.list_subfolders(nearest).into_iter();
            let wanted = Some(name.as_os_str());
            match subfolders.find(|subfolder| self.find_name(*subfolder) == wanted) {
                Some(subfolder) => nearest = subfolder,
                None => break,
            }
        }
        nearest
    }

    pub fn find_parent(&self, folder: FolderId) -> Option<FolderId> {
        let parent = self.find(folder)?.parent;
        parent.filter(|parent| parent.0 < folder.0)
    }

    pub(super) fn add_subfolder(
        &self,
        parent: FolderId,
        name: &OsStr,
        bytes: u64,
        identity: Option<&FileIdentity>,
    ) -> Option<FolderId> {
        let subfolder = Node::new(name.to_os_string(), Some(parent), bytes);
        let subfolder = subfolder.with_identity(identity);
        let id = self.add_in_front(parent, subfolder)?;
        self.find(parent)?.expect_one_more_part();
        Some(id)
    }

    pub(super) fn add_mount_point(
        &self,
        parent: FolderId,
        name: &OsStr,
        is_remote: bool,
    ) -> Option<FolderId> {
        let mount_point = Node::new_mount_point(name.to_os_string(), parent, is_remote);
        self.add_in_front(parent, mount_point)
    }

    pub(super) fn add_upwards(&self, folder: FolderId, totals: &OwnTotals) {
        for node in self.go_up(folder) {
            node.add(totals);
        }
    }

    pub(super) fn note(&self, folder: FolderId, note: Note) {
        if let Some(node) = self.find(folder) {
            node.note(note);
        }
    }

    pub(super) fn finish_own_entries(&self, folder: FolderId) {
        let mut from_here_up = self.go_up(folder).peekable();
        while let Some(node) = from_here_up.next() {
            if !node.finish_one_part() {
                return;
            }
            if let Some(parent) = from_here_up.peek() {
                node.tell(parent);
            }
        }
    }

    pub(super) fn note_shared_files_upwards(&self, folder: FolderId) {
        for node in self.go_up(folder) {
            if !node.note_late(Note::HoldsSharedFiles) {
                return;
            }
        }
    }

    #[cfg(test)]
    pub(super) fn add_linked_to_itself(&self, name: &OsStr) -> FolderId {
        let own_number = self.used_numbers.load(Ordering::Relaxed);
        let itself = FolderId(own_number);
        let mut looped = Node::new(name.to_os_string(), Some(itself), 0);
        looped.next_sibling = own_number;
        self.add(looped);
        if let Some(root) = self.find(ROOT) {
            root.first_subfolder.store(own_number, Ordering::Release);
        }
        itself
    }

    fn add_in_front(&self, parent: FolderId, mut subfolder: Node) -> Option<FolderId> {
        let first = &self.find(parent)?.first_subfolder;
        subfolder.next_sibling = first.load(Ordering::Relaxed);
        let id = self.add(subfolder)?;
        first.store(id.0, Ordering::Release);
        Some(id)
    }

    fn add(&self, node: Node) -> Option<FolderId> {
        let number = self.take_number()?;
        let slot = self.find_block(number)?.get_or_init(create_block);
        slot[number as usize % FOLDERS_IN_A_BLOCK].set(node).ok()?;
        Some(FolderId(number))
    }

    fn take_number(&self) -> Option<u32> {
        let mut number = self.used_numbers.load(Ordering::Relaxed);
        while self.find_block(number).is_some() {
            let taken = self.used_numbers.compare_exchange_weak(
                number,
                number + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
            match taken {
                Ok(_) => return Some(number),
                Err(latest) => number = latest,
            }
        }
        None
    }

    fn find_block(&self, number: u32) -> Option<&OnceLock<Block>> {
        self.blocks.get(number as usize / FOLDERS_IN_A_BLOCK)
    }

    fn find(&self, folder: FolderId) -> Option<&Node> {
        let block = self.find_block(folder.0)?.get()?;
        block[folder.0 as usize % FOLDERS_IN_A_BLOCK].get()
    }

    fn go_up(&self, folder: FolderId) -> impl Iterator<Item = &Node> {
        successors(Some(folder), |folder| self.find_parent(*folder))
            .filter_map(|folder| self.find(folder))
    }
}

fn create_block() -> Block {
    (0..FOLDERS_IN_A_BLOCK).map(|_| OnceLock::new()).collect()
}

fn find_listed(number: u32) -> Option<FolderId> {
    (number != NO_FOLDER).then_some(FolderId(number))
}
