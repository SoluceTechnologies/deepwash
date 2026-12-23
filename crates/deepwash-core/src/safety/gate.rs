use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::checks::{
    check_is_available, check_is_inside_root, check_kind, check_owner, is_strictly_inside,
    refuse_target,
};
use super::comparable_path::ComparablePath;
use super::environment::{Environment, read_sandbox_variable};
use super::forbidden_folder::{ForbiddenFolder, Reach};
use super::homes::{list_home_entries, resolve_account_home, resolve_home};
use super::link_names::LinkNames;
use super::location::{Location, locate, locate_root};
use super::protected::ProtectedPaths;
use super::sandbox::locate_sandbox;
use super::system::System;
use super::{Cleared, GateError, Guard, Refusal};
use crate::config::Loaded;
use crate::model::{Item, Target, Tool};
use crate::platform::{Dirs, Mounts, read_account_home};

pub struct Gate {
    protected: ProtectedPaths,
    kept: Vec<ForbiddenFolder>,
    mounts: Arc<Mounts>,
    sandbox: Option<PathBuf>,
    link_names: LinkNames,
    guards: Vec<(Tool, Arc<dyn Guard>)>,
}

impl Gate {
    pub fn new(dirs: &Dirs, loaded: &Loaded, mounts: Arc<Mounts>) -> Result<Self, GateError> {
        let sandbox = read_sandbox_variable();
        let environment = Environment {
            sandbox: sandbox.as_deref(),
            find_account_home: &read_account_home,
            variables: &|name| env::var_os(name),
        };
        Self::build(dirs, loaded, mounts, &environment)
    }

    pub(super) fn build(
        dirs: &Dirs,
        loaded: &Loaded,
        mounts: Arc<Mounts>,
        environment: &Environment,
    ) -> Result<Self, GateError> {
        let sandbox = environment.sandbox.map(locate_sandbox).transpose()?;
        if let Some(error) = &loaded.broken {
            return Err(GateError::BrokenConfig {
                message: error.to_string(),
            });
        }
        let dirs = resolve_home(dirs)?;
        let account_home = resolve_account_home(environment.find_account_home)?;
        let mut protected = ProtectedPaths::plan(
            System::CURRENT,
            &dirs,
            account_home.as_deref(),
            environment.variables,
        );
        let other_home = account_home.iter().filter(|home| **home != dirs.home);
        for home in other_home.chain([&dirs.home]) {
            protected.add_home_entries(list_home_entries(home)?);
        }
        protected.learn_from_disk();
        Ok(Self {
            protected,
            kept: loaded.config.keep.iter().map(|path| keep(path)).collect(),
            mounts,
            sandbox,
            link_names: LinkNames::new(System::CURRENT),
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
        match &item.target {
            Target::Path { path, .. } => self.check_location(item, locate(path, &self.link_names)?),
            Target::Docker { .. } => Err(refuse_target(item)),
        }
    }

    pub(super) fn check_location(
        &self,
        item: &Item,
        location: Location,
    ) -> Result<Cleared, Refusal> {
        let Target::Path {
            root,
            identity,
            method,
            ..
        } = &item.target
        else {
            return Err(refuse_target(item));
        };
        self.check_sandbox(&location.path)?;
        self.protected.check(&location)?;
        let (real_root, root_spellings) = locate_root(root)?;
        for spelling in &root_spellings {
            self.protected.check_names(spelling)?;
        }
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
        let compare = |path: &PathBuf| ComparablePath::new(System::CURRENT, path);
        let item = compare(&location.path);
        let spellings: Vec<_> = location.spellings.iter().map(compare).collect();
        for kept in &self.kept {
            let overlap = spellings
                .iter()
                .find_map(|spelling| kept.find_overlap_by_path(spelling, &item))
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

fn keep(path: &Path) -> ForbiddenFolder {
    let mut kept = ForbiddenFolder::new(System::CURRENT, path.to_path_buf(), Reach::Subtree);
    kept.learn_from_disk();
    kept
}
