use std::io;
use std::path::{Path, PathBuf};

use super::OwnRemovalError;
use super::records::{
    PACKAGE, find_formula_of_homebrew, find_root_of_cargo, is_in_a_build_folder,
    list_records_of_cargo,
};
use crate::applications::{Ask, Source, find_package_of};
use crate::exec::OwnerTools;
use crate::exec::owner::{FixedCommand, REMOVE_CARGO_PACKAGE, REMOVE_DEBIAN_PACKAGE};
use crate::model::FileIdentity;
use crate::platform::{metadata, resolve_path};
use crate::safety::{Gate, Refusal, System};
use crate::sanitize::clean_text;

const ON_WINDOWS: &str =
    "Windows does not remove a program that runs. Once Deepwash has ended, delete this file";

#[derive(Debug, PartialEq, Eq)]
pub enum OwnProgram {
    Package {
        file: PathBuf,
        manager: &'static str,
        command: String,
        needs_password: bool,
        removal: PackageRemoval,
    },
    File {
        file: PathBuf,
        identity: FileIdentity,
    },
    ByHand {
        file: Option<PathBuf>,
        what_to_do: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct PackageRemoval {
    pub(super) command: &'static FixedCommand,
    pub(super) given: PathBuf,
}

impl OwnProgram {
    pub fn file(&self) -> Option<&Path> {
        match self {
            Self::Package { file, .. } | Self::File { file, .. } => Some(file),
            Self::ByHand { file, .. } => file.as_deref(),
        }
    }

    pub fn say_what_to_do(&self) -> String {
        match self {
            Self::Package { command, .. } => format!("run: {command}"),
            Self::File { file, .. } => format!("delete this file: {}", file.display()),
            Self::ByHand { what_to_do, .. } => what_to_do.clone(),
        }
    }
}

pub(super) struct Search<'a> {
    pub running: io::Result<PathBuf>,
    pub system: System,
    pub gate: &'a Gate,
    pub tools: &'a OwnerTools,
    pub ask: Ask<'a>,
}

impl Search<'_> {
    pub fn find(&self) -> Result<OwnProgram, OwnRemovalError> {
        let running = self.running.as_deref().map_err(ToString::to_string);
        let found = running.and_then(|file| resolve_path(file).map_err(|error| error.to_string()));
        let file = match found {
            Ok(file) if is_named_as_deepwash(&file) => file,
            Ok(other) => {
                let other = clean_text(other.as_os_str());
                return Ok(not_known(&format!(
                    "'{other}' runs, which has another name"
                )));
            }
            Err(error) => return Ok(not_known(&error)),
        };
        if is_in_a_build_folder(&file) {
            return Err(OwnRemovalError::BuildFolder { file });
        }
        Ok(self
            .choose_way(&file)
            .unwrap_or_else(|what_to_do| OwnProgram::ByHand {
                file: Some(file),
                what_to_do,
            }))
    }

    fn choose_way(&self, file: &Path) -> Result<OwnProgram, String> {
        if let Some(formula) = find_formula_of_homebrew(file) {
            let formula = clean_text(formula);
            return Err(format!(
                "Homebrew installed it, and 'brew uninstall' may also remove other formulas that nothing needs any more, so Deepwash does not start it. Run: brew uninstall {formula}"
            ));
        }
        let not_sure = |why: String| {
            format!(
                "it is not known whether a package manager installed it ({why}), so remove it yourself"
            )
        };
        if let Some(root) = find_root_of_cargo(file).map_err(not_sure)? {
            let mut records = list_records_of_cargo(&root).into_iter();
            let kept = records.find_map(|record| self.gate.check_is_not_kept(&record).err());
            if let Some(refusal) = kept {
                return Err(format!(
                    "Cargo installed it, and its command would change a file that you keep: {refusal}"
                ));
            }
            return self.use_manager(file, "Cargo", &REMOVE_CARGO_PACKAGE, root);
        }
        let package = match self.system {
            System::Linux => find_package_of(file, self.ask).map_err(not_sure)?,
            System::MacOs | System::Windows => None,
        };
        match package {
            Some((Source::Apt, package)) if package == PACKAGE => {
                self.use_manager(file, "apt", &REMOVE_DEBIAN_PACKAGE, PathBuf::new())
            }
            Some((_, package)) => Err(format!(
                "the package '{package}' holds it, so remove that package with your package manager"
            )),
            None if self.system == System::Windows => Err(ON_WINDOWS.into()),
            None => self.take_the_file(file),
        }
    }

    fn use_manager(
        &self,
        file: &Path,
        manager: &'static str,
        fixed: &'static FixedCommand,
        given: PathBuf,
    ) -> Result<OwnProgram, String> {
        let command = self.tools.write_fixed(fixed, given.as_os_str());
        if self.system == System::Windows || !self.tools.has_fixed(fixed) {
            return Err(format!(
                "{manager} installed it. Once Deepwash has ended, run: {command}"
            ));
        }
        self.check_keep_list(file)
            .map_err(|refusal| format!("{refusal}. To remove it all the same, run: {command}"))?;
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

    fn take_the_file(&self, file: &Path) -> Result<OwnProgram, String> {
        let yourself = |why: String| format!("Deepwash leaves it, so delete it yourself: {why}");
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

fn is_named_as_deepwash(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().as_encoded_bytes();
    let start = name.get(..PACKAGE.len());
    start.is_some_and(|start| start.eq_ignore_ascii_case(PACKAGE.as_bytes()))
}

fn not_known(why: &str) -> OwnProgram {
    OwnProgram::ByHand {
        file: None,
        what_to_do: format!("its file is not known ({why}), so find it and delete it yourself"),
    }
}
