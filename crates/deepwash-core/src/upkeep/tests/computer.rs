use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::applications::{LocalPaths, RegistryView};
use crate::exec::{ProbeError, Program, Question};
use crate::model::CancelToken;
use crate::platform::{Mount, Mounts, RegistryValue, resolve_path};
use crate::safety::Reach;
use crate::upkeep::answer::Answer;
use crate::upkeep::computer::Computer;
use crate::upkeep::run::check_rows;
use crate::upkeep::task::{Check, Row};
use crate::upkeep::{Finding, Need};

const LONGEST_WAIT: Duration = Duration::from_secs(10);

type Answering = Box<dyn Fn(&[&OsStr]) -> Result<Vec<u8>, ProbeError> + Sync>;
type Listing = Option<Vec<RegistryValue>>;

pub struct TestComputer {
    _sandbox: TempDir,
    pub root: PathBuf,
    pub home: PathBuf,
    pub now: SystemTime,
    pub is_administrator: bool,
    pub cancel: CancelToken,
    pub variables: Vec<(&'static str, String)>,
    pub registry: Vec<(RegistryView, String, Listing)>,
    answers: Vec<(&'static Question, Answering)>,
    mounts: Vec<Mount>,
}

impl TestComputer {
    pub fn new() -> Self {
        let sandbox = TempDir::new().unwrap();
        let root = resolve_path(sandbox.path()).unwrap();
        let home = root.join("home/lena");
        fs::create_dir_all(&home).unwrap();
        Self {
            _sandbox: sandbox,
            root,
            home,
            now: SystemTime::now() + Duration::from_secs(60),
            is_administrator: false,
            cancel: CancelToken::new(),
            variables: Vec::new(),
            registry: Vec::new(),
            answers: Vec::new(),
            mounts: vec![Mount::on_a_local_disk("/")],
        }
    }

    pub fn with_systemd() -> Self {
        let computer = Self::new();
        computer.make_folder("run/systemd/system");
        computer
    }

    pub fn make_folder(&self, place: &str) -> PathBuf {
        let folder = self.root.join(place);
        fs::create_dir_all(&folder).unwrap();
        folder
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

    pub fn close(&self, place: &str) -> bool {
        self.set_mode(place, 0o000);
        fs::read_dir(self.root.join(place)).is_err()
    }

    pub fn open_again(&self, place: &str) {
        self.set_mode(place, 0o755);
    }

    pub fn set_mode(&self, place: &str, mode: u32) {
        use std::os::unix::fs::PermissionsExt;

        let mode = fs::Permissions::from_mode(mode);
        fs::set_permissions(self.root.join(place), mode).unwrap();
    }

    pub fn change_date(&self, place: &str, days_ago: u64) {
        let date = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
        let file = File::open(self.root.join(place)).unwrap();
        file.set_modified(date).unwrap();
    }

    pub fn mount_a_server(&mut self, place: &str) {
        let path = self.make_folder(place);
        self.mounts.push(Mount::on_a_server(path));
    }

    pub fn set_variable(&mut self, name: &'static str, value: impl Into<String>) {
        self.variables.push((name, value.into()));
    }

    pub fn answer(&mut self, question: &'static Question, text: &str) {
        let text = self.fill(text);
        self.answer_with(question, move |_| Ok(text.clone().into_bytes()));
    }

    pub fn answer_with(
        &mut self,
        question: &'static Question,
        answer: impl Fn(&[&OsStr]) -> Result<Vec<u8>, ProbeError> + Sync + 'static,
    ) {
        self.answers.push((question, Box::new(answer)));
    }

    pub fn fail(&mut self, question: &'static Question) {
        self.answer_with(question, |_| {
            Err(ProbeError::Failed {
                program: Program::Systemctl,
                code: Some(1),
                message: "made-up failure".into(),
            })
        });
    }

    pub fn fill(&self, text: &str) -> String {
        text.replace("{root}", self.root.to_str().unwrap())
    }

    pub fn check(&self, check: Check) -> Answer {
        self.use_computer(check)
    }

    pub fn check_all(&self, rows: &'static [Row]) -> Vec<Finding> {
        let (sender, receiver) = mpsc::channel();
        self.use_computer(|computer| {
            check_rows(rows, computer, &|finding| sender.send(finding).unwrap());
        });
        drop(sender);
        receiver.into_iter().collect()
    }

    fn use_computer<Outcome>(&self, work: impl Fn(&Computer) -> Outcome) -> Outcome {
        let ask = |question: &Question, files: &[&OsStr]| {
            assert!(question.longest_wait <= LONGEST_WAIT, "{question:?}");
            let mut answers = self.answers.iter();
            match answers.find(|(known, _)| *known == question) {
                Some((_, answer)) => answer(files),
                None => Err(ProbeError::NotInstalled {
                    program: Program::AptGet,
                }),
            }
        };
        let list_registry_values = |view: RegistryView, path: &str| {
            let mut registry = self.registry.iter();
            match registry.find(|(known, key, _)| *known == view && key == path) {
                Some((_, _, Some(values))) => Ok(Some(values.clone())),
                Some((_, _, None)) => Err(io::Error::other("made-up failure")),
                None => Ok(None),
            }
        };
        let mounts = Mounts::from_entries(self.mounts.clone()).unwrap();
        work(&Computer {
            root: &self.root,
            home: &self.home,
            local: LocalPaths::new(mounts, &self.home, Reach::everywhere_from(&self.root)),
            now: self.now,
            is_administrator: self.is_administrator,
            cancel: &self.cancel,
            ask: &ask,
            find_variable: &|name| {
                let mut variables = self.variables.iter();
                let (_, value) = variables.find(|(known, _)| *known == name)?;
                Some(value.into())
            },
            list_registry_values: &list_registry_values,
        })
    }
}

#[track_caller]
pub fn assert_needed(answer: &Answer, details: &[&str]) {
    assert!(matches!(answer.need, Need::Needed(_)), "{answer:?}");
    assert_eq!(answer.details, details);
}

#[track_caller]
pub fn assert_not_needed(answer: &Answer) {
    assert!(matches!(answer.need, Need::NotNeeded(_)), "{answer:?}");
}

#[track_caller]
pub fn assert_does_not_apply(answer: &Answer) {
    assert!(matches!(answer.need, Need::DoesNotApply(_)), "{answer:?}");
}

#[track_caller]
pub fn assert_unknown(answer: &Answer) {
    assert!(matches!(answer.need, Need::Unknown(_)), "{answer:?}");
}
