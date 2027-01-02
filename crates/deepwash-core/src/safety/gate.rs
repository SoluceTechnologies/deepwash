use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::checks::{
    check_is_available, check_is_inside_root, check_kind, check_owner, is_strictly_inside,
    refuse_target,
};
use super::comparable_path::ComparablePath;
use super::environment::{Environment, MountsLoader, read_system_environment};
use super::forbidden_folder::{ForbiddenFolder, Reach};
use super::homes::find_homes;
use super::link_names::LinkNames;
use super::location::{Location, locate, locate_root};
use super::protected::ProtectedPaths;
use super::sandbox::locate_sandbox;
use super::system::System;
use super::unasked_mount::ServedMounts;
use super::{Cleared, GateError, Guard, Refusal};
use crate::config::Loaded;
use crate::model::{FileIdentity, Item, Method, Target, Tool};
use crate::platform::{Dirs, Mounts};

pub struct Gate {
    protected: ProtectedPaths,
    kept: Vec<ForbiddenFolder>,
    load_mounts: MountsLoader,
    sandbox: Option<PathBuf>,
    link_names: LinkNames,
    guards: Vec<(Tool, Arc<dyn Guard>)>,
}

impl Gate {
    pub fn new(dirs: &Dirs, loaded: &Loaded) -> Result<Self, GateError> {
        Self::build(dirs, loaded, read_system_environment())
    }

    pub(super) fn build(
        dirs: &Dirs,
        loaded: &Loaded,
        environment: Environment,
    ) -> Result<Self, GateError> {
        let sandbox = environment
            .sandbox
            .as_deref()
            .map(locate_sandbox)
            .transpose()?;
        if let Some(error) = &loaded.broken {
            return Err(GateError::BrokenConfig {
                message: error.to_string(),
            });
        }
        let homes = find_homes(dirs, environment.find_account_home)?;
        let mut protected = ProtectedPaths::plan(
            System::CURRENT,
            &homes.dirs,
            homes.account_home.as_deref(),
            environment.variables,
        );
        protected.add_home_entries(homes.entries);
        let served = ServedMounts::read(environment.read_served_mounts);
        protected.learn_from_disk(&served);
        let kept = loaded.config.keep.iter();
        Ok(Self {
            protected,
            kept: kept.map(|path| keep(path, &served)).collect(),
            load_mounts: environment.load_mounts,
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
            Target::Path { path, .. } => self.check_location(item, self.locate(path)?),
            Target::Docker { .. } | Target::Owner { .. } | Target::Report { .. } => {
                Err(refuse_target(item))
            }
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
        let cleared = self.clear_place(&location, root, *identity, *method)?;
        self.check_path_guards(item, cleared.target(), &location.path)?;
        self.check_keep_list(&location)?;
        Ok(cleared)
    }

    pub(super) fn clear_place(
        &self,
        location: &Location,
        root: &Path,
        identity: FileIdentity,
        method: Method,
    ) -> Result<Cleared, Refusal> {
        self.check_sandbox(&location.path)?;
        let opened_row = self.protected.check(location, method)?;
        let cleared = self.clear_what_is_not_protected(location, root, identity, method)?;
        if let Some(opened_row) = opened_row {
            self.check_mounts(&location.path, opened_row)?;
        }
        Ok(cleared)
    }

    pub(super) fn clear_what_is_not_protected(
        &self,
        location: &Location,
        root: &Path,
        identity: FileIdentity,
        method: Method,
    ) -> Result<Cleared, Refusal> {
        self.check_sandbox(&location.path)?;
        let (real_root, root_spellings) = locate_root(root)?;
        for spelling in &root_spellings {
            self.protected.check_names(spelling)?;
        }
        check_is_inside_root(&location.path, &real_root)?;
        if location.meta.identity != identity {
            return Err(Refusal::Replaced {
                path: location.path.clone(),
            });
        }
        self.check_mounts(&location.path, &real_root)?;
        check_owner(&location.path, &location.meta)?;
        check_kind(location, method)?;
        let real_target = Target::Path {
            path: location.path.clone(),
            root: real_root,
            identity,
            method,
        };
        let protected_names = self.protected.list_names_inside(&location.path);
        Ok(Cleared::new(real_target, protected_names))
    }

    pub(super) fn locate(&self, path: &Path) -> Result<Location, Refusal> {
        locate(path, &self.link_names)
    }

    pub fn load_mounts(&self) -> io::Result<Arc<Mounts>> {
        (self.load_mounts)()
    }

    pub(super) fn sandbox(&self) -> Option<&Path> {
        self.sandbox.as_deref()
    }

    pub(super) fn check_protected(&self, location: &Location) -> Result<(), Refusal> {
        self.protected.check(location, Method::Delete).map(|_| ())
    }

    pub(super) fn check_protected_path(&self, path: &Path) -> Result<(), Refusal> {
        self.protected.check_path(path)
    }

    pub(super) fn load_mounts_for(&self, path: &Path) -> Result<Arc<Mounts>, Refusal> {
        self.load_mounts().map_err(|source| Refusal::UnknownMounts {
            path: path.to_path_buf(),
            source,
        })
    }

    pub(super) fn check_sandbox(&self, path: &Path) -> Result<(), Refusal> {
        match &self.sandbox {
            Some(sandbox) if !is_strictly_inside(path, sandbox) => Err(Refusal::OutsideSandbox {
                label: path.display().to_string(),
                sandbox: sandbox.clone(),
            }),
            _ => Ok(()),
        }
    }

    fn check_mounts(&self, path: &Path, folder_above: &Path) -> Result<(), Refusal> {
        let mounts = self.load_mounts_for(path)?;
        let mount_around = path
            .ancestors()
            .skip(1)
            .take_while(|folder| *folder != folder_above)
            .find(|folder| mounts.is_mount_point(folder));
        match mounts.at_or_below(path).or(mount_around) {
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
        self.check_has_a_guard(item, path)?;
        self.ask_guards(&Item {
            target: real_target.clone(),
            ..item.clone()
        })
    }

    pub(super) fn check_has_a_guard(&self, item: &Item, path: &Path) -> Result<(), Refusal> {
        if self.guards.iter().any(|(tool, _)| *tool == item.tool) {
            return Ok(());
        }
        Err(Refusal::NoGuard {
            path: path.to_path_buf(),
            tool: item.tool,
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

    pub(super) fn check_keep_list(&self, location: &Location) -> Result<(), Refusal> {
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

fn keep(path: &Path, served: &ServedMounts) -> ForbiddenFolder {
    let mut kept = ForbiddenFolder::new(System::CURRENT, path.to_path_buf(), Reach::Subtree);
    kept.learn_without_asking(served);
    kept
}
