use std::io;
use std::path::Path;

use super::checks::{check_is_available, is_strictly_inside, refuse_target};
use super::location::{Location, explain_read_error, locate};
use super::{Cleared, Gate, Refusal};
use crate::exec::opens_system_folder;
use crate::model::{Item, Target};
use crate::platform::{MountedThere, resolve_path};

impl Gate {
    pub(crate) fn check_owner(&self, item: &Item) -> Result<Cleared, Refusal> {
        self.check_folders_of_a_command(item)?;
        self.check_has_a_guard(item, item.find_path().unwrap_or(Path::new("")))?;
        self.ask_guards(item)?;
        Ok(Cleared::new(item.target.clone(), &[]))
    }

    pub(super) fn check_folders_of_a_command(&self, item: &Item) -> Result<(), Refusal> {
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
        if let Some(sandbox) = self.sandbox()
            && !stays_inside(sandbox, &item.target)
        {
            return Err(Refusal::OutsideSandbox {
                label,
                sandbox: sandbox.to_path_buf(),
            });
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
        for folder in also_changes {
            self.check_folder_and_its_end(folder, opens(folder))?;
        }
        Ok(())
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

    fn locate(&self, folder: &Path) -> Result<Location, Refusal> {
        locate(folder, self.link_names())
    }
}

fn stays_inside(sandbox: &Path, command: &Target) -> bool {
    let words = command.find_command_line().unwrap_or_default();
    let mut words = words.iter().map(Path::new);
    let program = words.find(|word| word.is_absolute());
    let is_inside = |path: &Path| is_strictly_inside(path, sandbox);
    program.is_some_and(is_inside) && command.list_changed_folders().all(is_inside)
}

fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}
