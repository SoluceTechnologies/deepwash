use std::io;
use std::path::{Path, PathBuf};

use super::fixtures::{GateOptions, TemporaryHome, describe_folder, locate_usual_dirs};
use crate::safety::GateError;
use crate::safety::homes::look_up_account_home;
use crate::safety::protected::ProtectedPaths;
use crate::safety::system::System;

struct Account {
    system: System,
    home: &'static str,
    odd_variables: &'static [&'static str],
    refused: &'static [&'static str],
    usable: &'static str,
}

const ACCOUNTS: [Account; 3] = [
    Account {
        system: System::Linux,
        home: "/home/me",
        odd_variables: &[
            "/",
            "/home",
            "/home/other",
            "/tmp",
            "/data/work",
            "/usr",
            "/usr/share",
            "/var",
            "/var/lib",
            "/etc/ssl",
            "/root",
        ],
        refused: &[
            "/home",
            "/home/me",
            "/home/me/Documents",
            "/home/me/.mozilla/firefox",
            "/home/me/.config/chromium/Default",
            "/home/me/.config/deepwash/config.toml",
            "/home/me/.local/share/keyrings/login.keyring",
            "/home/me/.kube/config",
            "/home/other",
            "/home/third",
            "/usr/share/doc/app",
            "/usr/lib/app",
            "/var/lib/docker/volumes",
            "/etc/ssl/certs/authority",
            "/root/app/target",
        ],
        usable: "/home/me/projects/app/target",
    },
    Account {
        system: System::MacOs,
        home: "/Users/me",
        odd_variables: &["/", "/Users", "/tmp", "/data", "/usr", "/private/var/db"],
        refused: &[
            "/Users/me",
            "/Users/me/Documents",
            "/Users/me/Library/Keychains/login.keychain-db",
            "/Users/me/Library/Application Support/Google/Chrome/Default",
            "/Users/other",
            "/private/var/db/receipts/app",
            "/usr/lib/app",
        ],
        usable: "/Users/me/projects/app/target",
    },
    Account {
        system: System::Windows,
        home: r"C:\Users\me",
        odd_variables: &[
            r"C:\",
            r"C:\Users",
            r"D:\work",
            r"C:\Windows\System32",
            r"C:\Program Files\App",
            r"\\localhost\C$",
        ],
        refused: &[
            r"C:\Users\me",
            r"C:\Users\me\Documents",
            r"C:\Users\me\AppData\Roaming\Mozilla\Firefox",
            r"C:\Users\me\AppData\Local\Microsoft\Vault\x",
            r"C:\Users\other",
            r"C:\Windows\System32\config\systemprofile\x",
            r"C:\Program Files\App\data\cache",
            r"\\localhost\C$\Users\me\projects\app",
        ],
        usable: r"C:\Users\me\projects\app\target",
    },
];

#[test]
fn an_odd_home_variable_leaves_the_home_of_the_account_protected() {
    for account in ACCOUNTS {
        for odd in account.odd_variables {
            let dirs = locate_usual_dirs(account.system, odd);
            let home = Some(Path::new(account.home));
            let protection = ProtectedPaths::plan(account.system, &dirs, home, &|_| None);
            for path in account.refused {
                let outcome = protection.check_path(Path::new(path));
                assert!(outcome.is_err(), "HOME={odd} {path}");
            }
            let outcome = protection.check_path(Path::new(account.usable));
            assert!(outcome.is_ok(), "HOME={odd} {outcome:?}");
        }
    }
}

#[test]
fn a_home_known_by_the_variable_only_is_protected_but_opens_nothing() {
    let dirs = locate_usual_dirs(System::Linux, "/data/me");
    let protection = ProtectedPaths::plan(System::Linux, &dirs, None, &|_| None);
    for path in ["/data/me/Documents", "/data/me/.mozilla/x", "/home/other"] {
        assert!(protection.check_path(Path::new(path)).is_err(), "{path}");
    }
    let usable = Path::new("/data/me/projects/app/target");
    assert!(protection.check_path(usable).is_ok());

    let dirs = locate_usual_dirs(System::Linux, "/var/lib/me");
    let protection = ProtectedPaths::plan(System::Linux, &dirs, None, &|_| None);
    let inside = Path::new("/var/lib/me/projects/app/target");
    assert!(protection.check_path(inside).is_err());
}

fn open_with_account_home(home: &TemporaryHome, account_home: PathBuf) -> Result<(), GateError> {
    let options = GateOptions {
        account_home: Some(account_home),
        ..GateOptions::default()
    };
    home.build_unguarded_gate(options).map(|_| ())
}

#[test]
fn the_gate_protects_both_homes() {
    let mut home = TemporaryHome::new();
    let account_home = home.dirs.home.clone();
    let documents = home.create_folder("Documents");
    let keys = home.create_folder(".docker/config.json");
    let project = home.create_folder("projects/app/target");
    home.dirs.home = home.create_folder("projects/odd");
    let other_documents = home.create_folder("Documents");
    let gate = home.build_gate(GateOptions {
        account_home: Some(account_home.clone()),
        ..GateOptions::default()
    });
    let check = |path: &Path| gate.check(&describe_folder(path, &account_home));
    for path in [account_home.clone(), documents, keys, other_documents] {
        assert!(check(&path).is_err(), "{}", path.display());
    }
    assert!(check(&project).is_ok());
}

#[test]
fn an_account_home_that_does_not_exist_adds_nothing() {
    let home = TemporaryHome::new();
    assert!(open_with_account_home(&home, home.path("missing")).is_ok());
}

#[test]
fn an_account_home_that_is_not_a_folder_adds_nothing() {
    let home = TemporaryHome::new();
    let file = home.create_file("projects/false");
    assert!(open_with_account_home(&home, file.join("below")).is_ok());
    assert!(open_with_account_home(&home, file).is_ok());
}

#[test]
fn an_account_home_that_is_not_a_full_path_is_ignored() {
    let found = look_up_account_home(&|| Ok(Some(".".into())));
    assert_eq!(found.unwrap(), None);
}

#[test]
fn an_account_home_that_cannot_be_looked_up_gives_no_gate() {
    let home = TemporaryHome::new();
    let outcome = home.build_gate_with_lookup(GateOptions::default(), &|| {
        Err(io::Error::other("the user database is damaged"))
    });
    assert!(matches!(outcome, Err(GateError::UnknownAccount { .. })));
    let gate = home.build_gate_with_lookup(GateOptions::default(), &|| Ok(None));
    assert!(gate.is_ok());
}
