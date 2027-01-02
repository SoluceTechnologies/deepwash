use std::io;
use std::path::{Path, PathBuf};

use super::checks::{check_is_available, check_owner, refuse_target};
use super::location::{explain_read_error, find_link_that_leads_nowhere, resolve_existing_part};
use super::protected::packages::find_protected_name;
use super::{Cleared, Gate, Refusal, System};
use crate::exec::{Emptied, accepts_values_of, find_owner_row, opens_system_folder};
use crate::model::{Item, Target, Tool};
use crate::platform::{Kind, MountedThere, metadata, resolve_path};

impl Gate {
    pub(crate) fn check_owner(&self, item: &Item) -> Result<Cleared, Refusal> {
        self.check_folders_of_a_command(item)?;
        let shown = item.find_path().unwrap_or(Path::new(&item.label));
        self.check_has_a_guard(item, shown)?;
        self.ask_guards(item)?;
        Ok(Cleared::new(item.target.clone(), &[]))
    }

    pub(crate) fn check_folders_of_a_command(&self, item: &Item) -> Result<(), Refusal> {
        check_is_available(item)?;
        let Target::Owner {
            command,
            extra,
            place,
            also_changes,
            ..
        } = &item.target
        else {
            return Err(refuse_target(item));
        };
        let label = item.label.clone();
        let named = extra.iter().map(Path::new);
        let named = named.filter(|value| value.is_absolute());
        let folders = place.iter().chain(also_changes).map(PathBuf::as_path);
        self.check_sandbox_of_a_command(item, folders.chain(named))?;
        if command.belongs_to() != item.tool {
            return Err(refuse_target(item));
        }
        let opens = |folder: &Path| opens_system_folder(*command, extra, folder);
        let effect = find_owner_row(*command, System::CURRENT).map(|row| row.empties);
        let is_about_no_folder = command.belongs_to() == Tool::Optimize
            && effect == Some(Emptied::Nothing)
            && also_changes.is_empty();
        match place {
            _ if command.uninstalls() => check_names_what_goes(item)?,
            Some(place) => self.check_its_folder(place, opens(place))?,
            None if is_about_no_folder => return Ok(()),
            None => return Err(Refusal::NoFolder { label }),
        }
        if let (Some(place), Some(Emptied::WritesIn(_))) = (place, effect) {
            check_may_be_written(place)?;
        }
        let is_there = |folder: &&PathBuf| folder.symlink_metadata().is_ok();
        let changed = also_changes.iter();
        for folder in changed.filter(|folder| !command.uninstalls() || is_there(folder)) {
            self.check_folder_and_its_end(folder, opens(folder))?;
        }
        Ok(())
    }

    fn check_its_folder(&self, place: &Path, is_opened: bool) -> Result<(), Refusal> {
        let real = resolve_path(place).map_err(|source| explain_read_error(place, source))?;
        if real != place {
            return Err(Refusal::Replaced {
                path: place.to_path_buf(),
            });
        }
        self.check_real_folder(place, is_opened)
    }

    fn check_sandbox_of_a_command<'a>(
        &self,
        item: &Item,
        mut folders: impl Iterator<Item = &'a Path>,
    ) -> Result<(), Refusal> {
        if self.sandbox().is_none() {
            return Ok(());
        }
        let words = item.target.find_command_line().unwrap_or_default();
        let program = words.iter().map(Path::new).find(|word| word.is_absolute());
        let program = program.ok_or_else(|| refuse_target(item))?;
        self.check_sandbox(program)?;
        let real = resolve_path(program).map_err(|source| explain_read_error(program, source))?;
        self.check_sandbox(&real)?;
        folders.try_for_each(|folder| {
            self.check_sandbox(folder)?;
            if let Some(link) = find_link_that_leads_nowhere(folder) {
                return Err(Refusal::Gone {
                    path: link.to_path_buf(),
                });
            }
            self.check_sandbox(&resolve_existing_part(folder))
        })
    }

    fn check_folder_and_its_end(&self, folder: &Path, is_opened: bool) -> Result<(), Refusal> {
        match resolve_path(folder) {
            Ok(real) if real == folder => self.check_real_folder(folder, is_opened),
            Ok(real) => {
                self.check_keep_list(&self.locate(folder)?)?;
                self.check_real_folder(&real, false)
            }
            Err(error) if is_missing(&error) && is_opened => Ok(()),
            Err(error) if is_missing(&error) => self.check_protected_path(folder),
            Err(error) => Err(explain_read_error(folder, error)),
        }
    }

    pub(super) fn check_real_folder(&self, real: &Path, is_opened: bool) -> Result<(), Refusal> {
        self.check_sandbox(real)?;
        let location = self.locate(real)?;
        self.check_keep_list(&location)?;
        if is_opened {
            self.check_names(real)?;
        } else {
            self.check_protected(&location)?;
        }
        let mounts = self.load_mounts_for(real)?;
        let mount = match mounts.find_what_is_mounted_at(real) {
            MountedThere::AnotherFolder(folder) if is_opened => {
                return Err(Refusal::ShowsAnotherFolder {
                    path: real.to_path_buf(),
                    folder,
                });
            }
            MountedThere::ItsOwnFolder if is_opened => mounts.find_below(real),
            _ => mounts.at_or_below(real),
        };
        match mount {
            Some(mount) => Err(Refusal::MountInside {
                path: real.to_path_buf(),
                mount: mount.to_path_buf(),
            }),
            None => Ok(()),
        }
    }
}

fn check_may_be_written(folder: &Path) -> Result<(), Refusal> {
    let found = metadata(folder).map_err(|source| explain_read_error(folder, source))?;
    if found.kind != Kind::Dir {
        return Err(Refusal::NotAFolder {
            path: folder.to_path_buf(),
        });
    }
    check_owner(folder, &found)
}

fn check_names_what_goes(item: &Item) -> Result<(), Refusal> {
    let Target::Owner {
        command,
        extra,
        place: None,
        shown: Some(shown),
        ..
    } = &item.target
    else {
        return Err(refuse_target(item));
    };
    let is_whole = item.tool == Tool::Uninstall && !shown.is_empty();
    if !is_whole || !accepts_values_of(*command, extra) {
        return Err(refuse_target(item));
    }
    match find_protected_name(*command, extra) {
        Some((name, reason)) => Err(Refusal::NeededPackage {
            label: item.label.clone(),
            name: name.to_string(),
            reason,
        }),
        None => Ok(()),
    }
}

fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}
