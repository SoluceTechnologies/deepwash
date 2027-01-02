use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::{ThreadPool, ThreadPoolBuilder};

use super::discover::{Discovery, FolderChooser, FolderContext, discover};
use super::error::WalkerError;
use super::explore::{Exploration, Explored, FolderEntry, explore, look_at};
use super::measure::{Measured, Sight, measure};
use crate::model::CancelToken;
use crate::platform::Mounts;

const ONE_THREAD_PER_CORE: usize = 0;

pub struct Walker {
    pool: ThreadPool,
    mounts: Arc<Mounts>,
}

impl Walker {
    pub fn new(threads: Option<usize>, mounts: Arc<Mounts>) -> Result<Self, WalkerError> {
        let pool = ThreadPoolBuilder::new()
            .num_threads(threads.unwrap_or(ONE_THREAD_PER_CORE))
            .thread_name(|index| format!("deepwash-scan-{index}"))
            .build()?;
        Ok(Self { pool, mounts })
    }

    pub(crate) fn mounts(&self) -> &Arc<Mounts> {
        &self.mounts
    }

    pub fn measure(&self, path: &Path, cancel: &CancelToken) -> Measured {
        measure(&self.pool, &self.mounts, path, cancel, &|_, _| {})
    }

    pub fn explore(&self, exploration: Exploration, cancel: &CancelToken) -> Explored {
        explore(&self.pool, &self.mounts, &exploration.share_tree(), cancel)
    }

    pub fn look_at(&self, path: &Path, cancel: &CancelToken) -> io::Result<FolderEntry> {
        look_at(&self.pool, &self.mounts, path, cancel)
    }

    pub(crate) fn inspect(
        &self,
        path: &Path,
        mounts: &Mounts,
        cancel: &CancelToken,
        look: &(impl Fn(&Path, Sight) + Sync),
    ) -> Measured {
        measure(&self.pool, mounts, path, cancel, look)
    }

    pub fn discover<Context: FolderContext>(
        &self,
        roots: Vec<(PathBuf, Context)>,
        cancel: &CancelToken,
        choose_folders: &FolderChooser<Context>,
    ) -> Discovery {
        discover(&self.pool, &self.mounts, roots, cancel, choose_folders)
    }
}
