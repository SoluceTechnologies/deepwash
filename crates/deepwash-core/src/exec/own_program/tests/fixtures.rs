use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::exec::own_program::plan::plan_with;
use crate::exec::own_program::remove::remove_with;
use crate::exec::own_program::search::Search;
use crate::exec::{
    OwnProgram, OwnRemoval, OwnRemovalError, OwnerTools, ProbeError, Program, Question, Step,
};
use crate::model::CancelToken;
use crate::platform::resolve_path;
use crate::run_lock::lock;
use crate::safety::System;
use crate::safety::tests::fixtures::{GateOptions, TemporaryHome};

pub const SUDO: &str = "printf '%s\\n' \"$*\" >> sudo.log
case \"$*\" in *' -v') exit 0;; esac
while [ $# -gt 0 ] && [ \"$1\" != -- ]; do shift; done
shift
exec \"$@\"";

pub struct Installed {
    pub home: TemporaryHome,
    pub root: PathBuf,
    pub program: PathBuf,
    pub keep: Vec<PathBuf>,
    pub system: System,
    pub is_root: bool,
    answers: Vec<(Program, Result<String, String>)>,
}

impl Installed {
    pub fn at(place: &str) -> Self {
        let home = TemporaryHome::new();
        let program = home.create_file(place);
        let root = resolve_path(home.outer_folder()).unwrap().join("system");
        let installed = Self {
            home,
            root,
            program,
            keep: Vec::new(),
            system: System::Linux,
            is_root: false,
            answers: Vec::new(),
        };
        for folder in ["", "usr", "usr/bin", "user-bin"] {
            let folder = installed.root.join(folder);
            fs::create_dir(&folder).unwrap();
            fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
        }
        for file in [
            "own/config/deepwash/config.toml",
            "own/cache/deepwash/last_totals.json",
            "own/state/deepwash/journal.jsonl",
            "own/state/deepwash/journal.1.jsonl",
            "own/state/deepwash/journal.4.jsonl",
            "own/state/deepwash/config.lock",
            "own/state/deepwash/run.lock",
            "own/cache/deepwash/last_totals.json.12.0.tmp",
        ] {
            installed.home.create_file(file);
        }
        installed
    }

    pub fn by_hand() -> Self {
        Self::at("programs/deepwash")
    }

    pub fn with_apt(script: &str) -> Self {
        let mut installed = Self::by_hand();
        let owner = format!("deepwash: {}\n", installed.program.display());
        installed.answer(Program::DpkgQuery, Ok(&owner));
        installed.add_program("usr/bin/sudo", SUDO);
        installed.add_program("usr/bin/dpkg", script);
        installed
    }

    pub fn add_program(&self, place: &str, script: &str) {
        let program = self.root.join(place);
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
    }

    pub fn answer(&mut self, program: Program, answer: Result<&str, &str>) {
        self.answers.retain(|(known, _)| *known != program);
        let answer = answer.map(str::to_string).map_err(str::to_string);
        self.answers.push((program, answer));
    }

    fn search<Found>(&self, work: impl FnOnce(&Search) -> Found) -> Found {
        let gate = self.home.build_gate(GateOptions {
            keep: self.keep.clone(),
            ..GateOptions::default()
        });
        let ask = |question: &Question, _: &[&std::ffi::OsStr]| {
            let program = question_program(question);
            let mut answers = self.answers.iter();
            match answers.find(|(asked, _)| *asked == program) {
                Some((_, Ok(answer))) => Ok(answer.clone().into()),
                Some((_, Err(message))) => Err(ProbeError::Failed {
                    program,
                    code: Some(1),
                    message: message.clone(),
                }),
                None => Err(ProbeError::NotInstalled { program }),
            }
        };
        let mut tools = OwnerTools::in_folder(&self.root);
        tools.act_as_the_administrator(self.is_root);
        work(&Search {
            running: Ok::<_, io::Error>(self.program.clone()),
            system: self.system,
            gate: &gate,
            tools: &tools,
            ask: &ask,
        })
    }

    pub fn plan_keeping(&self, keeps_settings: bool) -> Result<OwnRemoval, OwnRemovalError> {
        self.search(|search| plan_with(&self.home.dirs, search, keeps_settings))
    }

    pub fn plan(&self) -> OwnRemoval {
        self.plan_keeping(false).unwrap()
    }

    pub fn find_program(&self) -> OwnProgram {
        self.plan().program
    }

    pub fn remove(&self, shown: &OwnRemoval) -> Result<Vec<Step>, OwnRemovalError> {
        self.remove_unless(shown, &CancelToken::new())
    }

    pub fn remove_unless(
        &self,
        shown: &OwnRemoval,
        cancel: &CancelToken,
    ) -> Result<Vec<Step>, OwnRemovalError> {
        let held = lock(&self.home.dirs).unwrap();
        self.search(|search| remove_with(shown, &self.home.dirs, search, held, cancel))
    }

    pub fn has(&self, place: &str) -> bool {
        self.home.path(place).symlink_metadata().is_ok()
    }

    pub fn list_own(&self) -> Vec<String> {
        let mut found = Vec::new();
        list(&self.home.path("own"), &self.home.path("own"), &mut found);
        found.sort();
        found
    }
}

fn question_program(question: &Question) -> Program {
    let name = question.name();
    match name.split(' ').next() {
        Some("dpkg-query") => Program::DpkgQuery,
        Some("rpm") => Program::Rpm,
        _ => Program::Pacman,
    }
}

fn list(folder: &Path, root: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).into_iter().flatten() {
        let path = entry.unwrap().path();
        found.push(path.strip_prefix(root).unwrap().display().to_string());
        if !path.is_symlink() {
            list(&path, root, found);
        }
    }
}
