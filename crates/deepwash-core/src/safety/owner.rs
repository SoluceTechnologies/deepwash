use std::io;
use std::path::{Path, PathBuf};

use super::checks::{check_is_available, check_owner, refuse_target};
use super::location::explain_read_error;
use super::{Cleared, Gate, Refusal, System};
use crate::exec::{Emptied, find_owner_row, opens_system_folder};
use crate::model::{Item, Target};
use crate::platform::{Kind, MountedThere, metadata, resolve_path};

impl Gate {
    pub(crate) fn check_owner(&self, item: &Item) -> Result<Cleared, Refusal> {
        self.check_folders_of_a_command(item)?;
        self.check_has_a_guard(item, item.find_path().unwrap_or(Path::new("")))?;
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
        self.check_sandbox_of_a_command(item, place.iter().chain(also_changes))?;
        if command.belongs_to() != item.tool {
            return Err(refuse_target(item));
        }
        let row = find_owner_row(*command, System::CURRENT);
        let effect = row.map(|row| row.empties);
        if effect == Some(Emptied::Nothing) && place.is_none() && also_changes.is_empty() {
            return Ok(());
        }
        let place = place.as_deref().ok_or(Refusal::NoFolder { label })?;
        let real = resolve_path(place).map_err(|source| explain_read_error(place, source))?;
        if real != place {
            return Err(Refusal::Replaced {
                path: place.to_path_buf(),
            });
        }
        let opens = |folder: &Path| opens_system_folder(*command, extra, folder);
        self.check_real_folder(place, opens(place))?;
        if matches!(effect, Some(Emptied::OnlyWritesIn(_))) {
            check_may_be_written(place)?;
        }
        for folder in also_changes {
            self.check_folder_and_its_end(folder, opens(folder))?;
        }
        Ok(())
    }

    fn check_sandbox_of_a_command<'a>(
        &self,
        item: &Item,
        mut folders: impl Iterator<Item = &'a PathBuf>,
    ) -> Result<(), Refusal> {
        let Some(sandbox) = self.sandbox() else {
            return Ok(());
        };
        let words = item.target.find_command_line().unwrap_or_default();
        let program = words.iter().map(Path::new).find(|word| word.is_absolute());
        let program = program.ok_or_else(|| Refusal::OutsideSandbox {
            label: item.label.clone(),
            sandbox: sandbox.to_path_buf(),
        })?;
        self.check_sandbox(program)?;
        let real = resolve_path(program).map_err(|source| explain_read_error(program, source))?;
        self.check_sandbox(&real)?;
        folders.try_for_each(|folder| self.check_sandbox(folder))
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
        if !is_opened {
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

fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}
