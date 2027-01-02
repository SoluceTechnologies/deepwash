use std::fs::{self, File, FileTimes};
use std::os::windows::fs::FileTimesExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::exec::owner::entries::remove_here;
use crate::exec::owner::offer::Offers;
use crate::exec::owner::{OwnerError, OwnerFolders, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Size, Target};
use crate::platform::is_elevated;
use crate::safety::System;
use crate::safety::tests::fixtures::report_not_run;

const ADMINISTRATORS: &str = "*S-1-5-32-544";
const USERS: &str = "*S-1-5-32-545";
const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

struct MadeUpWindows {
    _folder: TempDir,
    tools: OwnerTools,
    place: PathBuf,
}

impl MadeUpWindows {
    fn new() -> Option<Self> {
        if !is_elevated() {
            report_not_run("only an administrator can give a file to another account");
            return None;
        }
        let folder = TempDir::new().unwrap();
        let mut tools = OwnerTools::in_folder(folder.path());
        tools.is_administrator = true;
        tools.asks_the_system = true;
        let place = tools.root().join("Temp");
        fs::create_dir(&place).unwrap();
        Some(Self {
            _folder: folder,
            tools,
            place,
        })
    }

    fn plant(&self, name: &str, owner: &str, days: u32) -> PathBuf {
        let path = self.place.join(name);
        fs::write(&path, vec![1; 20_000]).unwrap();
        set_days(&path, days);
        let mut giving = Command::new("icacls");
        let given = giving.arg(&path).args(["/setowner", owner]).status();
        assert!(given.unwrap().success());
        path
    }

    fn search(&self) -> Offers {
        let folders = OwnerFolders {
            home: &self.place,
            local_data: &self.place,
            only_entry: None,
        };
        let offers = self.tools.search(
            OwnerCommand::WindowsTemp,
            System::Windows,
            &folders,
            &CancelToken::new(),
        );
        offers.unwrap_or_else(|problem| panic!("{problem:?}"))
    }

    fn find_only(&self) -> (PathBuf, Vec<String>) {
        let mut found = self.search().found;
        assert_eq!(found.len(), 1);
        let Target::Owner { place, extra, .. } = found.remove(0).target else {
            panic!("an owner command was expected");
        };
        (place.unwrap(), extra)
    }

    fn refuse(&self, path: &Path, values: &[String]) {
        let error = remove_here(&self.tools, path, values).unwrap_err();
        assert!(matches!(error, OwnerError::EntryLeftWhole(_)), "{error}");
        assert!(path.exists());
    }
}

fn set_days(path: &Path, days: u32) {
    let date = SystemTime::now() - ONE_DAY * days;
    let times = FileTimes::new().set_modified(date).set_created(date);
    let file = File::options().write(true).open(path).unwrap();
    file.set_times(times).unwrap();
}

#[test]
fn only_an_old_file_of_the_administrators_is_offered_and_goes() {
    let Some(windows) = MadeUpWindows::new() else {
        return;
    };
    let old = windows.plant("old.log", ADMINISTRATORS, 30);
    windows.plant("new.log", ADMINISTRATORS, 2);
    windows.plant("of-somebody.log", USERS, 30);
    let linked = windows.plant("linked.log", ADMINISTRATORS, 30);
    fs::hard_link(&linked, windows.place.join("other-name.log")).unwrap();
    fs::create_dir(windows.place.join("folder")).unwrap();
    assert_eq!(windows.search().left_alone.len(), 1);
    let (path, values) = windows.find_only();
    assert_eq!(path, old);
    let freed = remove_here(&windows.tools, &path, &values).unwrap();
    assert!(matches!(freed, Size::Exact(20_000..)), "{freed:?}");
    assert!(!old.exists());
    assert_eq!(fs::read_dir(&windows.place).unwrap().count(), 5);
}

#[test]
fn a_file_that_is_open_or_was_replaced_stays() {
    let Some(windows) = MadeUpWindows::new() else {
        return;
    };
    let file = windows.plant("service.log", ADMINISTRATORS, 30);
    let (path, values) = windows.find_only();
    let open = File::open(&file).unwrap();
    windows.refuse(&path, &values);
    drop(open);
    fs::rename(&file, windows.place.join("moved.log")).unwrap();
    windows.plant("service.log", ADMINISTRATORS, 30);
    windows.refuse(&path, &values);
}

#[test]
fn an_ordinary_terminal_shows_the_folder_locked_and_removes_nothing() {
    let Some(mut windows) = MadeUpWindows::new() else {
        return;
    };
    windows.plant("old.log", ADMINISTRATORS, 30);
    let (path, values) = windows.find_only();
    windows.tools.is_administrator = false;
    let offers = windows.search().found;
    assert_eq!(offers.len(), 1);
    let reason = offers[0].why_it_cannot_run.as_deref().unwrap();
    assert!(
        reason.contains("Open a terminal as administrator"),
        "{reason}"
    );
    assert_eq!(offers[0].target.find_path(), Some(windows.place.as_path()));
    windows.refuse(&path, &values);
}
