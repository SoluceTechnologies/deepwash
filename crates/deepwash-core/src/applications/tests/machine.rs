use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::applications::local_paths::LocalPaths;
use crate::applications::machine::Machine;
use crate::applications::times::Times;
use crate::applications::{Application, Installed};
use crate::exec::{ProbeError, Program, Question, RPM_PACKAGES};
use crate::platform::{Mount, Mounts, resolve_path};
use crate::safety::Reach;

type Answer = Box<dyn Fn(&[&OsStr]) -> Result<Vec<u8>, ProbeError> + Sync>;

pub const OWNERS_OF_THE_SYSTEM: &str = "apt: {root}/usr/bin/apt-get\n\
    acme-kernel: {root}/lib/modules/7.0.0-made-up\n\
    acme-shell: {root}/usr/bin/acme-shell\n";

const KERNEL_NAME: &str = "proc/sys/kernel/osrelease";

pub struct TestMachine {
    _sandbox: TempDir,
    pub root: PathBuf,
    pub home: PathBuf,
    pub own_program: Option<PathBuf>,
    pub shell: Option<PathBuf>,
    pub administrator_shell: PathBuf,
    pub variables: Vec<(&'static str, String)>,
    answers: Vec<(&'static Question, Answer)>,
    mounts: Vec<Mount>,
}

impl TestMachine {
    pub fn new() -> Self {
        let sandbox = TempDir::new().unwrap();
        let root = resolve_path(sandbox.path()).unwrap();
        let home = root.join("home/lena");
        fs::create_dir_all(&home).unwrap();
        let machine = Self {
            own_program: None,
            shell: Some("/bin/acme-shell".into()),
            administrator_shell: "/bin/acme-shell".into(),
            variables: Vec::new(),
            _sandbox: sandbox,
            home,
            root,
            answers: Vec::new(),
            mounts: vec![Mount::on_a_local_disk("/")],
        };
        machine.write(KERNEL_NAME, "7.0.0-made-up\n");
        machine
    }

    pub fn write(&self, place: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let file = self.root.join(place);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, content).unwrap();
        file
    }

    pub fn link(&self, place: &str, target: impl AsRef<Path>) {
        let link = self.root.join(place);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    pub fn add_entry(&self, place: &str, name: &str, more: &str) {
        let content = format!("[Desktop Entry]\nType=Application\nName={name}\n{more}\n");
        self.write(place, content);
    }

    pub fn mount_a_server(&mut self, place: &str) {
        let path = self.root.join(place);
        fs::create_dir_all(&path).unwrap();
        self.mounts.push(Mount::on_a_server(path));
    }

    pub fn answer(&mut self, question: &'static Question, text: &str) {
        self.plant_what_is_asked_about(question);
        let text = text.replace("{root}", self.root.to_str().unwrap());
        self.answer_with(question, move |_| Ok(text.clone().into_bytes()));
    }

    pub fn answer_with(
        &mut self,
        question: &'static Question,
        answer: impl Fn(&[&OsStr]) -> Result<Vec<u8>, ProbeError> + Sync + 'static,
    ) {
        self.answers.push((question, Box::new(answer)));
    }

    fn plant_what_is_asked_about(&self, question: &Question) {
        if question.name() == RPM_PACKAGES.name() {
            self.write("var/lib/rpm/Packages", "");
        }
    }

    pub fn fail(&mut self, question: &'static Question) {
        self.plant_what_is_asked_about(question);
        self.answer_with(question, |_| {
            Err(ProbeError::Failed {
                program: Program::Git,
                code: Some(2),
                message: "made-up failure".into(),
            })
        });
    }

    pub fn list(&self, list: fn(&Machine) -> Installed) -> Installed {
        let ask = |question: &Question, files: &[&OsStr]| {
            let mut answers = self.answers.iter();
            match answers.find(|(known, _)| *known == question) {
                Some((_, answer)) => answer(files),
                None => Err(ProbeError::NotInstalled {
                    program: Program::Git,
                }),
            }
        };
        let machine = Machine {
            root: &self.root,
            home: &self.home,
            own_program: self.own_program.as_deref(),
            shells: self
                .shell
                .clone()
                .map(|shell| vec![shell, self.administrator_shell.clone()]),
            local: LocalPaths::new(
                Mounts::from_entries(self.mounts.clone()).unwrap(),
                &self.home,
                Reach::everywhere_from(&self.root),
            ),
            ask: &ask,
            times: &Times::default(),
            find_variable: &|name| {
                let mut variables = self.variables.iter();
                let (_, value) = variables.find(|(known, _)| *known == name)?;
                Some(value.into())
            },
        };
        list(&machine)
    }
}

pub fn list_names(applications: &[Application]) -> Vec<&str> {
    let names = applications.iter();
    names.map(|application| application.name.as_str()).collect()
}

pub fn find<'a>(applications: &'a [Application], name: &str) -> &'a Application {
    let mut applications = applications.iter();
    applications
        .find(|application| application.name == name)
        .unwrap()
}
