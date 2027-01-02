use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::account::find_home_of_the_account;
use crate::exec::trash::{Trash, TrashError};
use crate::model::Method;
use crate::platform::{Dirs, metadata};
use crate::safety::tests::fixtures::{TemporaryHome, report_not_run, with_method};
use crate::safety::{Cleared, Refusal};

const MAY_USE_IT: &str = "DEEPWASH_TEST_REAL_TRASH";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub struct RealTrash {
    pub home: TemporaryHome,
    pub trash: Trash,
    _turn: MutexGuard<'static, ()>,
}

impl RealTrash {
    pub fn open() -> Option<Self> {
        if env::var_os(MAY_USE_IT).is_none() {
            report_not_run("the real Trash of this account is used only where the tests may");
            return None;
        }
        Some(Self {
            home: TemporaryHome::new(),
            trash: Trash::of_this_account(&Dirs::from_env().unwrap()),
            _turn: ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner),
        })
    }

    pub fn create_file(&self) -> PathBuf {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("deepwash-test-{}-{number}.txt", process::id());
        self.home.create_file(&format!("Downloads/{name}"))
    }

    pub fn clear(&self, path: &Path) -> Cleared {
        let item = with_method(self.home.describe(path), Method::Trash);
        self.home.open_gate().check(&item).unwrap()
    }

    pub fn take(&self, path: &Path) -> Result<PathBuf, TrashError> {
        self.trash.take(&self.clear(path))
    }
}

pub fn take_back(place: &Path) {
    let name = place.file_name().unwrap().to_str().unwrap();
    if place.is_dir() {
        fs::remove_dir_all(place).unwrap();
    } else {
        fs::remove_file(place).unwrap();
    }
    if let Some(end) = name.strip_prefix("$R").filter(|_| cfg!(windows)) {
        fs::remove_file(place.with_file_name(format!("$I{end}"))).unwrap();
    }
}

#[test]
fn a_made_up_home_never_reaches_the_trash_of_the_account() {
    let home = TemporaryHome::new();
    let file = home.create_file("Downloads/setup.pkg");
    let item = with_method(home.describe(&file), Method::Trash);
    let cleared = home.open_gate().check(&item).unwrap();
    let trash = Trash::of_this_account(&home.dirs);
    let error = trash.take(&cleared).unwrap_err();
    assert!(
        error.to_string().contains("your home folder is set to"),
        "{error}"
    );
    assert!(file.exists());
}

#[test]
fn a_file_and_a_folder_reach_the_real_trash_and_keep_their_identity() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let folder = file.with_extension("folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("inside"), "content").unwrap();
    let home = find_home_of_the_account(&Dirs::from_env().unwrap()).unwrap();
    for (path, inside) in [(&file, ""), (&folder, "inside")] {
        let identity = metadata(path).unwrap().identity;
        assert_eq!(real.trash.explain_why_it_stays(path, &identity), None);
        let place = real.take(path).unwrap();
        assert!(!path.exists());
        assert_eq!(metadata(&place).unwrap().identity, identity);
        let content = if inside.is_empty() {
            place.clone()
        } else {
            place.join(inside)
        };
        assert_eq!(fs::read_to_string(content).unwrap(), "content");
        if cfg!(target_os = "macos") {
            assert_eq!(place.parent().unwrap(), home.join(".Trash"));
        } else {
            let text = place.to_str().unwrap().to_lowercase();
            assert!(text.contains(r"\$recycle.bin\"), "{text}");
        }
        take_back(&place);
    }
}

#[test]
fn a_taken_name_in_the_real_trash_is_not_overwritten() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let first = real.take(&file).unwrap();
    fs::write(&file, "another one").unwrap();
    let second = real.take(&file).unwrap();
    assert_ne!(first, second);
    assert_eq!(fs::read_to_string(&first).unwrap(), "content");
    assert_eq!(fs::read_to_string(&second).unwrap(), "another one");
    take_back(&first);
    take_back(&second);
}

#[test]
fn a_replaced_file_never_reaches_the_real_trash() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let cleared = real.clear(&file);
    let letter = real.create_file();
    let (file_too, letter_too) = (file.clone(), letter.clone());
    let change = move |step| {
        if step == Step::OpeningItem {
            fs::rename(&letter_too, &file_too).unwrap();
        }
    };
    let (outcome, _) = interfere(change, || real.trash.take(&cleared));
    let error = outcome.unwrap_err();
    assert!(
        matches!(error, TrashError::Refused(Refusal::Replaced { .. })),
        "{error}"
    );
    assert!(file.exists() && !letter.exists());
}
