use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::comparable_path::ComparablePath;
use super::forbidden_folder::{ForbiddenFolder, Reach};
use super::location::{Location, locate, locate_root};
use super::protected::ProtectedPaths;
use super::sandbox::locate_sandbox;
use super::system::System;
use super::{Cleared, GateError, Guard, Refusal};
use crate::config::Loaded;
use crate::model::{Item, Method, State, Target, Tool};
use crate::platform::{Dirs, Kind, Meta, Mounts, VariableLookup, resolve_path};

const SANDBOX_VARIABLE: &str = "DEEPWASH_SANDBOX";

pub struct Gate {
    protected: ProtectedPaths,
    kept: Vec<ForbiddenFolder>,
    mounts: Arc<Mounts>,
    sandbox: Option<PathBuf>,
    guards: Vec<(Tool, Arc<dyn Guard>)>,
}

impl Gate {
    pub fn new(dirs: &Dirs, loaded: &Loaded, mounts: Arc<Mounts>) -> Result<Self, GateError> {
        let sandbox = env::var_os(SANDBOX_VARIABLE);
        Self::build(dirs, loaded, mounts, sandbox.as_deref(), &|name| {
            env::var_os(name)
        })
    }

    pub(super) fn build(
        dirs: &Dirs,
        loaded: &Loaded,
        mounts: Arc<Mounts>,
        sandbox: Option<&OsStr>,
        variables: VariableLookup,
    ) -> Result<Self, GateError> {
        if let Some(error) = &loaded.broken {
            return Err(GateError::BrokenConfig {
                message: error.to_string(),
            });
        }
        let dirs = resolve_home(dirs)?;
        let mut protected = ProtectedPaths::plan(System::CURRENT, &dirs, variables);
        protected.learn_from_disk();
        Ok(Self {
            protected,
            kept: loaded.config.keep.iter().map(|path| keep(path)).collect(),
            mounts,
            sandbox: sandbox.map(locate_sandbox).transpose()?,
            guards: Vec::new(),
        })
    }

    #[must_use]
    pub fn with_guard(mut self, tool: Tool, guard: Arc<dyn Guard>) -> Self {
        self.guards.push((tool, guard));
        self
    }

    pub fn check(&self, item: &Item) -> Result<Cleared, Refusal> {
        check_is_available(item)?;
        let Target::Path {
            path,
            root,
            identity,
            method,
        } = &item.target
        else {
            return Err(Refusal::WrongTarget {
                label: item.label.clone(),
            });
        };
        let location = locate(path)?;
        self.check_sandbox(&location.path)?;
        self.protected.check(&location)?;
        let real_root = locate_root(root)?;
        check_is_inside_root(&location.path, &real_root)?;
        if location.meta.identity != *identity {
            return Err(Refusal::Replaced {
                path: location.path,
            });
        }
        self.check_mounts(&location.path, &real_root)?;
        check_owner(&location.path, &location.meta)?;
        check_kind(&location, *method)?;
        let real_target = Target::Path {
            path: location.path.clone(),
            root: real_root,
            identity: *identity,
            method: *method,
        };
        self.check_path_guards(item, &real_target, &location.path)?;
        self.check_keep_list(&location)?;
        Ok(Cleared::new(real_target))
    }

    pub(super) fn sandbox(&self) -> Option<&Path> {
        self.sandbox.as_deref()
    }

    fn check_sandbox(&self, path: &Path) -> Result<(), Refusal> {
        match &self.sandbox {
            Some(sandbox) if !is_strictly_inside(path, sandbox) => Err(Refusal::OutsideSandbox {
                label: path.display().to_string(),
                sandbox: sandbox.clone(),
            }),
            _ => Ok(()),
        }
    }

    fn check_mounts(&self, path: &Path, root: &Path) -> Result<(), Refusal> {
        let mount_around = path
            .ancestors()
            .skip(1)
            .take_while(|folder| *folder != root)
            .find(|folder| self.mounts.is_mount_point(folder));
        match self.mounts.at_or_below(path).or(mount_around) {
            Some(mount) => Err(Refusal::MountInside {
                path: path.to_path_buf(),
                mount: mount.to_path_buf(),
            }),
            None => Ok(()),
        }
    }

    fn check_path_guards(
        &self,
        item: &Item,
        real_target: &Target,
        path: &Path,
    ) -> Result<(), Refusal> {
        if !self.guards.iter().any(|(tool, _)| *tool == item.tool) {
            return Err(Refusal::NoGuard {
                path: path.to_path_buf(),
                tool: item.tool,
            });
        }
        self.ask_guards(&Item {
            target: real_target.clone(),
            ..item.clone()
        })
    }

    pub(super) fn ask_guards(&self, item: &Item) -> Result<(), Refusal> {
        for (tool, guard) in &self.guards {
            if *tool == item.tool {
                guard.still_ok(item).map_err(|reason| Refusal::Guard {
                    label: item.label.clone(),
                    reason,
                })?;
            }
        }
        Ok(())
    }

    fn check_keep_list(&self, location: &Location) -> Result<(), Refusal> {
        let item = ComparablePath::new(System::CURRENT, &location.path);
        for kept in &self.kept {
            let overlap = kept
                .find_overlap_by_path(&item)
                .or_else(|| kept.find_overlap_on_disk(&item, &location.place));
            if let Some(overlap) = overlap {
                return Err(Refusal::Kept {
                    path: location.path.clone(),
                    folder: kept.path().to_path_buf(),
                    overlap,
                });
            }
        }
        Ok(())
    }
}

pub(super) fn check_owner(path: &Path, meta: &Meta) -> Result<(), Refusal> {
    let path = path.to_path_buf();
    match meta.owner_is_me {
        Some(true) => Ok(()),
        Some(false) => Err(Refusal::NotOwner { path }),
        None => Err(Refusal::UndeterminedOwner { path }),
    }
}

fn resolve_home(dirs: &Dirs) -> Result<Dirs, GateError> {
    let home = resolve_path(&dirs.home).map_err(|source| GateError::HomeNotReachable {
        folder: dirs.home.clone(),
        source,
    })?;
    Ok(Dirs {
        home,
        ..dirs.clone()
    })
}

fn keep(path: &Path) -> ForbiddenFolder {
    let mut kept = ForbiddenFolder::new(System::CURRENT, path.to_path_buf(), Reach::Subtree);
    kept.learn_from_disk();
    kept
}

pub(super) fn check_is_available(item: &Item) -> Result<(), Refusal> {
    match &item.state {
        State::Available => Ok(()),
        State::Protected(reason) | State::Skipped(reason) => Err(Refusal::NotAvailable {
            label: item.label.clone(),
            reason: reason.clone(),
        }),
    }
}

fn check_is_inside_root(path: &Path, root: &Path) -> Result<(), Refusal> {
    if is_strictly_inside(path, root) {
        return Ok(());
    }
    Err(Refusal::OutsideRoot {
        path: path.to_path_buf(),
        root: root.to_path_buf(),
    })
}

fn is_strictly_inside(path: &Path, folder: &Path) -> bool {
    path != folder && path.starts_with(folder)
}

fn check_kind(location: &Location, method: Method) -> Result<(), Refusal> {
    let path = location.path.clone();
    match location.meta.kind {
        Kind::Other => Err(Refusal::UnknownKind { path }),
        Kind::File | Kind::Symlink if method == Method::EmptyContents => {
            Err(Refusal::NotAFolder { path })
        }
        Kind::File | Kind::Symlink | Kind::Dir => Ok(()),
    }
}
