use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::listing::{Listing, Problem};
use super::mounted::find_remote_mount;
use super::moved_folders::{FolderVariables, is_at_or_below, read_folder_variables};
use super::spots::Starts;
use super::surroundings::Surroundings;
use crate::model::CancelToken;
use crate::platform::{DirEntryMeta, Dirs, Meta, RunningPrograms, normalize_for_comparison};
use crate::providers::remote_way::read_link;
use crate::rules::Rule;
use crate::safety::{System, resolve_existing_part, walk_through_links};
use crate::scan::Listed;

const NOT_PERMITTED: i32 = 1;
const FILE_BEHIND_FULL_DISK_ACCESS: &str = "Library/Application Support/com.apple.TCC/TCC.db";
const TRASH_OF_MACOS: &str = ".Trash";
const FOLDERS_OF_OTHER_APPLICATIONS: [&str; 2] = ["Library/Containers", "Library/Group Containers"];

pub struct Survey<'a> {
    pub(super) surroundings: &'a Surroundings<'a>,
    pub(super) home: PathBuf,
    own_folders: Vec<PathBuf>,
    folder_variables: FolderVariables,
    pub(super) cancel: &'a CancelToken,
    wanted: Option<PathBuf>,
    real_folders: RefCell<HashMap<PathBuf, Result<PathBuf, Problem>>>,
    listings: RefCell<HashMap<PathBuf, Result<Rc<Listing>, Problem>>>,
    programs: OnceCell<Option<RunningPrograms>>,
    has_full_disk_access: OnceCell<bool>,
}

impl<'a> Survey<'a> {
    pub fn new(dirs: &Dirs, surroundings: &'a Surroundings<'a>, cancel: &'a CancelToken) -> Self {
        let own_folders = [&dirs.config, &dirs.state, &dirs.cache].into_iter();
        let home = resolve_existing_part(&dirs.home);
        let resolve = |path: &Path| match find_remote_mount(surroundings, &home, path) {
            Some(_) => path.to_path_buf(),
            None => resolve_existing_part(path),
        };
        let folder_variables =
            read_folder_variables(surroundings.system, &home, surroundings.variables, &resolve);
        let own_folders = own_folders.map(|folder| normalize_for_comparison(&resolve(folder)));
        Self {
            surroundings,
            folder_variables,
            own_folders: own_folders.collect(),
            home,
            cancel,
            wanted: None,
            real_folders: RefCell::default(),
            listings: RefCell::default(),
            programs: OnceCell::new(),
            has_full_disk_access: OnceCell::new(),
        }
    }

    #[must_use]
    pub fn looking_only_for(self, path: &Path) -> Self {
        Self {
            wanted: Some(path.to_path_buf()),
            ..self
        }
    }

    pub fn system(&self) -> System {
        self.surroundings.system
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn starts(&self) -> Starts<'_> {
        Starts {
            home: &self.home,
            moved_folders: &self.folder_variables.moved,
            variables: self.surroundings.variables,
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn concerns_what_is_wanted(&self, path: &Path, rule: &Rule) -> bool {
        self.wanted.as_ref().is_none_or(|wanted| {
            is_at_or_below(wanted, path) || rule.keeps_something() && is_at_or_below(path, wanted)
        })
    }

    pub fn find_wanted_name(&self) -> Option<&str> {
        self.wanted.as_ref()?.file_name()?.to_str()
    }

    pub fn find_variable_that_leads_around(&self, path: &Path) -> Option<&'static str> {
        let mut shared = self.folder_variables.shared.iter();
        let found = shared.find(|shared| is_at_or_below(path, &shared.folder))?;
        Some(found.variable)
    }

    pub fn find_programs(&self) -> Option<&RunningPrograms> {
        let programs = self.programs.get_or_init(self.surroundings.read_programs);
        programs.as_ref()
    }

    pub fn has_failed_to_list_programs(&self) -> bool {
        matches!(self.programs.get(), Some(None))
    }

    pub fn is_inside_the_home(&self, path: &Path) -> bool {
        is_at_or_below(path, &self.home)
    }

    pub fn is_around_what_must_stay(&self, path: &Path) -> bool {
        let path = normalize_for_comparison(path);
        let mut own_folders = self.own_folders.iter();
        normalize_for_comparison(&self.home).starts_with(&path)
            || own_folders.any(|own| own.starts_with(&path) || path.starts_with(own))
    }

    pub fn resolve(&self, path: &Path) -> Result<PathBuf, Problem> {
        self.check_way_through_links(path)?;
        self.check_is_near(path)?;
        let resolved = self.surroundings.disk.resolve(path);
        resolved.map_err(|error| self.explain(&error))
    }

    pub fn resolve_folder(&self, folder: &Path) -> Result<PathBuf, Problem> {
        if let Some(known) = self.real_folders.borrow().get(folder) {
            return known.clone();
        }
        let resolved = self.resolve(folder);
        let mut real_folders = self.real_folders.borrow_mut();
        real_folders.insert(folder.to_path_buf(), resolved.clone());
        resolved
    }

    pub fn describe(&self, path: &Path) -> Result<Meta, Problem> {
        self.check_access(path)?;
        self.check_holder_is_near(path)?;
        let described = self.surroundings.disk.describe(path);
        described.map_err(|error| self.explain(&error))
    }

    pub fn read_link(&self, link: &Path) -> Result<PathBuf, Problem> {
        self.check_access(link)?;
        self.check_holder_is_near(link)?;
        let target = self.surroundings.disk.read_link(link);
        target.map_err(|error| self.explain(&error))
    }

    pub fn list_matches(&self, folder: &Path) -> Result<Rc<Listing>, Problem> {
        let wanted = self.wanted.as_ref();
        let Some(name) = wanted.and_then(|wanted| wanted.iter().nth(folder.iter().count())) else {
            return self.list(folder);
        };
        let mut listing = Listing::default();
        match self.describe(&folder.join(name)) {
            Ok(meta) => listing.add(Ok(DirEntryMeta {
                name: name.to_os_string(),
                meta,
            })),
            Err(Problem::Missing) => {}
            Err(problem) => return Err(problem),
        }
        Ok(Rc::new(listing))
    }

    pub fn list(&self, folder: &Path) -> Result<Rc<Listing>, Problem> {
        if let Some(known) = self.listings.borrow().get(folder) {
            return known.clone();
        }
        let listing = self.read_listing(folder);
        let mut listings = self.listings.borrow_mut();
        listings.insert(folder.to_path_buf(), listing.clone());
        listing
    }

    fn read_listing(&self, folder: &Path) -> Result<Rc<Listing>, Problem> {
        self.check_access(folder)?;
        self.check_is_near(folder)?;
        let mut listing = Listing::default();
        let disk = self.surroundings.disk;
        let listed = disk.list(folder, self.mounts(), &mut |listed| match listed {
            Listed::Entry(entry) => listing.add(Ok(entry)),
            Listed::MountPoint(name) => self.add_mount_point(&mut listing, folder, name),
            Listed::Unreadable(error) => listing.add(Err(error)),
        });
        match listed {
            Ok(()) => Ok(Rc::new(listing)),
            Err(error) => Err(self.explain(&error)),
        }
    }

    fn check_way_through_links(&self, path: &Path) -> Result<(), Problem> {
        if self.system() != System::MacOs || self.has_full_disk_access() {
            return Ok(());
        }
        let problem = Cell::new(None);
        let disk = self.surroundings.disk;
        let walk = walk_through_links(path, &|entered| {
            if self.is_of_another_application(entered) {
                problem.set(Some(Problem::NeedsPermission));
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            read_link(disk, entered)
        });
        walk.map_err(|error| problem.take().unwrap_or_else(|| self.explain(&error)))
    }

    fn check_access(&self, path: &Path) -> Result<(), Problem> {
        let needs_permission = self.system() == System::MacOs
            && self.is_of_another_application(path)
            && !self.has_full_disk_access();
        (!needs_permission)
            .then_some(())
            .ok_or(Problem::NeedsPermission)
    }

    pub fn hides_its_contents(&self, path: &Path) -> bool {
        self.system() == System::MacOs
            && is_at_or_below(path, &self.home.join(TRASH_OF_MACOS))
            && !self.has_full_disk_access()
    }

    fn has_full_disk_access(&self) -> bool {
        *self.has_full_disk_access.get_or_init(|| {
            let file = self.home.join(FILE_BEHIND_FULL_DISK_ACCESS);
            self.surroundings.disk.can_open(&file)
        })
    }

    fn is_of_another_application(&self, path: &Path) -> bool {
        let path = normalize_for_comparison(path);
        let mut folders = FOLDERS_OF_OTHER_APPLICATIONS.iter();
        folders.any(|folder| {
            let folder = normalize_for_comparison(&self.home.join(folder));
            path.starts_with(folder)
        })
    }

    fn explain(&self, error: &io::Error) -> Problem {
        let is_hidden_by_macos =
            self.system() == System::MacOs && error.raw_os_error() == Some(NOT_PERMITTED);
        match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Problem::Missing,
            _ if is_hidden_by_macos => Problem::NeedsPermission,
            _ => Problem::Unreadable(error.to_string()),
        }
    }
}
