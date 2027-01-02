use std::io;
use std::path::{Path, PathBuf};

use super::OwnRemovalError;
use super::records::{
    PACKAGE, find_formula_of_homebrew, find_root_of_cargo, is_in_a_build_folder,
    list_records_of_cargo,
};
use crate::applications::{Ask, Source, find_package_of};
use crate::exec::owner::{FixedCommand, REMOVE_CARGO_PACKAGE, REMOVE_DEBIAN_PACKAGE};
use crate::exec::{OwnerTools, write_with_variables};
use crate::model::FileIdentity;
use crate::platform::{metadata, resolve_path};
use crate::safety::{Gate, Refusal, System};
use crate::sanitize::clean_text;

const ON_WINDOWS: &str =
    "Windows does not remove a program that runs, so wait until this command has ended";
const WITH_HOMEBREW: &str = "Deepwash does not start it, because Homebrew may then also remove other formulas that nothing needs any more";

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
        advice: Advice,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    pub what_to_do: String,
    pub why: String,
}

impl Advice {
    fn new(what_to_do: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            what_to_do: what_to_do.into(),
            why: why.into(),
        }
    }

    fn run(command: &str, why: impl Into<String>) -> Self {
        Self::new(format!("run: {command}"), why)
    }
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
            Self::File { file, .. } => format!("run: {}", write_removal_of(file)),
            Self::ByHand { advice, .. } => advice.what_to_do.clone(),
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
            .unwrap_or_else(|advice| OwnProgram::ByHand {
                file: Some(file),
                advice,
            }))
    }

    fn choose_way(&self, file: &Path) -> Result<OwnProgram, Advice> {
        if let Some(formula) = find_formula_of_homebrew(file) {
            let formula = clean_text(formula);
            return Err(Advice::run(
                &format!("brew uninstall {formula}"),
                WITH_HOMEBREW,
            ));
        }
        let not_sure = |why: String| {
            Advice::new(
                "remove it in the way in which you installed it",
                format!("it is not known whether a package manager did that: {why}"),
            )
        };
        if let Some(root) = find_root_of_cargo(file).map_err(not_sure)? {
            let mut records = list_records_of_cargo(&root).into_iter();
            let kept = records.find_map(|record| self.gate.check_is_not_kept(&record).err());
            if let Some(refusal) = kept {
                let given = root.as_os_str();
                return Err(Advice::run(
                    &self.tools.write_fixed(&REMOVE_CARGO_PACKAGE, given),
                    format!("Cargo would change a file that you keep: {refusal}"),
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
            Some((_, package)) => Err(Advice::new(
                format!("remove the package '{package}' with your package manager"),
                "this package holds the program",
            )),
            None if self.system == System::Windows => Err(Advice::new(
                format!("delete this file: {}", file.display()),
                ON_WINDOWS,
            )),
            None => self.take_the_file(file),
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

fn write_removal_of(file: &Path) -> String {
    let file = file.to_string_lossy().into_owned();
    write_with_variables(&["sudo".into(), "rm".into(), file], &[])
}

fn is_named_as_deepwash(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().as_encoded_bytes();
    let start = name.get(..PACKAGE.len());
    start.is_some_and(|start| start.eq_ignore_ascii_case(PACKAGE.as_bytes()))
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
