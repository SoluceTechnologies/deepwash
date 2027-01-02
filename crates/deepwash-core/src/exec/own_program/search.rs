use std::io;
use std::path::{Path, PathBuf};

use super::install_source::{find_running_file, find_source};
use super::program::{Advice, PackageRemoval, write_removal_of};
use super::records::{is_in_a_build_folder, list_records_of_cargo};
use super::{InstallSource, OwnProgram, OwnRemovalError};
use crate::applications::Ask;
use crate::exec::OwnerTools;
use crate::exec::owner::{FixedCommand, REMOVE_CARGO_PACKAGE, REMOVE_DEBIAN_PACKAGE};
use crate::platform::metadata;
use crate::safety::{Gate, Refusal, System};

const ON_WINDOWS: &str =
    "Windows does not remove a program that runs, so wait until this command has ended";
const LEFT_TO_ITS_ACCOUNT: &str =
    "Deepwash runs as root, and does not start a program of a person with these rights";
const WITH_HOMEBREW: &str = "Deepwash does not start it, because Homebrew may then also remove other formulas that nothing needs any more";

pub(super) struct Search<'a> {
    pub running: io::Result<PathBuf>,
    pub system: System,
    pub gate: &'a Gate,
    pub tools: &'a OwnerTools,
    pub ask: Ask<'a>,
}

impl Search<'_> {
    pub fn find(&self) -> Result<OwnProgram, OwnRemovalError> {
        let file = match self.find_running_file() {
            Ok(file) => file,
            Err(why) => return Ok(not_known(&why)),
        };
        if is_in_a_build_folder(&file) {
            return Err(OwnRemovalError::BuildFolder { file });
        }
        Ok(self
            .choose_way(&file)
            .unwrap_or_else(|advice| OwnProgram::ByHand {
                file: Some(file),
                advice,
            }))
    }

    fn find_running_file(&self) -> Result<PathBuf, String> {
        find_running_file(self.running.as_deref())
    }

    fn choose_way(&self, file: &Path) -> Result<OwnProgram, Advice> {
        let source = find_source(file, self.system, self.ask).map_err(|why| {
            Advice::new(
                "remove it in the way in which you installed it",
                format!("it is not known whether a package manager did that: {why}"),
            )
        })?;
        match source {
            InstallSource::Homebrew(formula) => Err(Advice::run(
                &format!("brew uninstall {formula}"),
                WITH_HOMEBREW,
            )),
            InstallSource::Cargo(root) => {
                let mut records = list_records_of_cargo(&root).into_iter();
                let kept = records.find_map(|record| self.gate.check_is_not_kept(&record).err());
                if let Some(refusal) = kept {
                    let given = root.as_os_str();
                    return Err(Advice::run(
                        &self.tools.write_fixed(&REMOVE_CARGO_PACKAGE, given),
                        format!("Cargo would change a file that you keep: {refusal}"),
                    ));
                }
                self.use_manager(file, "Cargo", &REMOVE_CARGO_PACKAGE, root)
            }
            InstallSource::Apt => {
                self.use_manager(file, "apt", &REMOVE_DEBIAN_PACKAGE, PathBuf::new())
            }
            InstallSource::AnotherPackage(package) => Err(Advice::new(
                format!("remove the package '{package}' with your package manager"),
                "this package holds the program",
            )),
            InstallSource::ByHand if self.system == System::Windows => Err(Advice::new(
                format!("delete this file: {}", file.display()),
                ON_WINDOWS,
            )),
            InstallSource::ByHand => self.take_the_file(file),
        }
    }

    fn use_manager(
        &self,
        file: &Path,
        manager: &'static str,
        fixed: &'static FixedCommand,
        given: PathBuf,
    ) -> Result<OwnProgram, Advice> {
        let command = self.tools.write_fixed(fixed, given.as_os_str());
        if self.system == System::Windows {
            return Err(Advice::run(&command, ON_WINDOWS));
        }
        if !self.tools.has_fixed(fixed) {
            let why = format!(
                "{manager} installed it, and '{}' was not found",
                fixed.program
            );
            return Err(Advice::run(&command, why));
        }
        if self.tools.leaves_fixed_to_its_account(fixed) {
            return Err(Advice::run(&command, LEFT_TO_ITS_ACCOUNT));
        }
        self.check_keep_list(file)
            .map_err(|refusal| Advice::run(&command, refusal.to_string()))?;
        Ok(OwnProgram::Package {
            file: file.to_path_buf(),
            manager,
            command,
            needs_password: self.tools.needs_sudo_for(fixed),
            removal: PackageRemoval {
                command: fixed,
                given,
            },
        })
    }

    fn take_the_file(&self, file: &Path) -> Result<OwnProgram, Advice> {
        let yourself = |why: String| Advice::run(&write_removal_of(file), why);
        let found = metadata(file).map_err(|error| yourself(error.to_string()))?;
        self.check_keep_list(file)
            .map_err(|refusal| yourself(refusal.to_string()))?;
        match self.gate.clear_own_program(file, found.identity) {
            Ok(_) => Ok(OwnProgram::File {
                file: file.to_path_buf(),
                identity: found.identity,
            }),
            Err(refusal) => Err(yourself(refusal.to_string())),
        }
    }

    fn check_keep_list(&self, file: &Path) -> Result<(), Refusal> {
        for path in self.running.iter().map(PathBuf::as_path).chain([file]) {
            self.gate.check_is_not_kept(path)?;
        }
        Ok(())
    }
}

fn not_known(why: &str) -> OwnProgram {
    OwnProgram::ByHand {
        file: None,
        advice: Advice::new(
            "find the file of the program and delete it",
            format!("it is not known which file that is: {why}"),
        ),
    }
}
