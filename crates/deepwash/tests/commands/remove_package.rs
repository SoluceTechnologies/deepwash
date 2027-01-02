use std::path::PathBuf;

use crate::answering::{Answered, answer};
use crate::guarded_script::{GuardedScript, Settings};
use crate::made_up_system::{MadeUpSystem, PASSWORD, QUESTION_OF_SUDO};
use crate::remove::Installed;
use crate::support::{create_file, is_there, report_not_run};

const DPKG: &str = "echo \"$*\" > \"$SYSTEM/dpkg.log\"
[ -e \"$SYSTEM/../Zoé Martin/.own/state/deepwash/journal.jsonl\" ] && echo there > \"$SYSTEM/journal.log\"
exec /bin/rm \"$SYSTEM/../Zoé Martin/programs/deepwash\"";

struct Packaged {
    root: PathBuf,
    installed: Installed,
}

impl Packaged {
    fn new() -> Self {
        let system = MadeUpSystem::new();
        system.add_program("usr/bin/dpkg", DPKG);
        system.add_program(
            "user-bin/dpkg-query",
            "[ \"$1\" = --search ] && echo \"deepwash: $3\"",
        );
        let MadeUpSystem { home, root } = system;
        let installed = Installed::in_home(home);
        for file in ["journal.jsonl", "run.lock"] {
            let state = installed.home.locate_dirs().state;
            create_file(&state.join(file), 1, 10);
        }
        Self { root, installed }
    }

    fn is_taken_by_homebrew(&mut self) {
        let keg = self.installed.home.locate(&["Cellar", "deepwash", "2.0.0"]);
        create_file(&keg.join("INSTALL_RECEIPT.json"), 30, 10);
        let program = keg.join("bin").join("deepwash");
        std::fs::create_dir(program.parent().unwrap()).unwrap();
        std::fs::hard_link(&self.installed.program, &program).unwrap();
        self.installed.program = program;
    }

    fn run(&self, typed: &str) -> Option<Answered> {
        let program = self.installed.program.to_str().unwrap();
        let search_path = format!("{}:/usr/bin:/bin", self.root.join("user-bin").display());
        let settings = Settings {
            variables: &[
                ("DEEPWASH_TEST_SYSTEM", self.root.to_str().unwrap()),
                ("DEEPWASH", program),
                ("PATH", &search_path),
            ],
            is_in_sandbox: true,
            ..Settings::default()
        };
        let command = "cd /; \"$DEEPWASH\" remove --apply";
        let Some(script) = GuardedScript::start(&self.installed.home, command, &settings) else {
            report_not_run("the program 'script' is not installed");
            return None;
        };
        let is_asked = |text: &[u8]| text.ends_with(b"[y/N] ");
        Some(answer(script, "", is_asked, typed))
    }

    fn has(&self, name: &str) -> bool {
        self.root.join(name).exists()
    }

    fn has_history(&self) -> bool {
        is_there(
            &self
                .installed
                .home
                .locate_dirs()
                .state
                .join("journal.jsonl"),
        )
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_packaged_program_is_removed_by_its_manager() {
    let packaged = Packaged::new();
    let Some(no) = packaged.run("n\n") else {
        return;
    };
    assert_eq!(no.code, 0, "{}", no.text);
    assert!(
        no.text.contains("The program, installed with apt"),
        "{}",
        no.text
    );
    assert!(
        no.text.contains("/usr/bin/dpkg --remove deepwash"),
        "{}",
        no.text
    );
    assert!(!no.text.contains(QUESTION_OF_SUDO), "{}", no.text);
    for told in [
        "for every account of this computer",
        "sudo rm -r /root/",
        "Permanently remove Deepwash and the files under 'Goes'? [y/N] ",
    ] {
        assert!(no.text.contains(told), "{told}: {}", no.text);
    }

    let wrong = packaged.run("y\nwrong\n").unwrap();
    assert_eq!(wrong.code, 1, "{}", wrong.text);
    assert!(!packaged.has("dpkg.log") && packaged.has_history());
    assert!(is_there(&packaged.installed.program));

    let yes = packaged.run(&format!("y\n{PASSWORD}\n")).unwrap();
    assert_eq!(yes.code, 0, "{}", yes.text);
    let asked = std::fs::read_to_string(packaged.root.join("dpkg.log")).unwrap();
    assert_eq!(asked, "--remove deepwash\n");
    assert!(
        packaged.has("journal.log"),
        "the journal went before the program"
    );
    assert!(!is_there(&packaged.installed.program) && !packaged.has_history());
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_program_that_stays_is_told_in_the_question_and_nothing_to_remove_asks_nothing() {
    let mut packaged = Packaged::new();
    packaged.is_taken_by_homebrew();
    let totals = packaged.installed.home.locate_dirs().cache;
    create_file(&totals.join("last_totals.json"), 1, 10);
    let Some(ran) = packaged.run("y\n") else {
        return;
    };
    let question =
        "Remove only the files under 'Goes'? The program and its settings are left for you. [y/N] ";
    assert!(ran.text.contains(question), "{}", ran.text);
    assert_eq!(ran.code, 0, "{}", ran.text);
    assert!(!is_there(&totals) && packaged.has_history());

    let ran = packaged.run("").unwrap();
    assert_eq!(ran.code, 0, "{}", ran.text);
    assert!(!ran.text.contains("[y/N]"), "{}", ran.text);
    assert!(!ran.text.contains("Goes"), "{}", ran.text);
    assert!(ran.text.contains("brew uninstall deepwash"), "{}", ran.text);
    assert!(packaged.has_history());
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_manager_that_fails_is_tried_again_before_the_manual_way() {
    let packaged = Packaged::new();
    let dpkg = packaged.root.join("usr/bin/dpkg");
    std::fs::write(&dpkg, "#!/bin/sh\necho 'dpkg was locked' >&2\nexit 2\n").unwrap();
    let Some(ran) = packaged.run(&format!("y\n{PASSWORD}\n")) else {
        return;
    };
    assert_eq!(ran.code, 1, "{}", ran.text);
    let (_, left) = ran.text.rsplit_once("Left for you").unwrap();
    let again = left.find("'deepwash remove --apply' again").unwrap();
    let by_hand = left.find("/usr/bin/dpkg --remove deepwash").unwrap();
    assert!(again < by_hand, "{left}");
    assert!(packaged.has_history());
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn somebody_with_version_one_beside_a_beta_is_told_to_go_on() {
    let packaged = Packaged::new();
    let other = packaged.root.join("user-bin/deepwash");
    std::fs::copy(packaged.root.join("usr/bin/dpkg"), other).unwrap();
    let Some(ran) = packaged.run("n\n") else {
        return;
    };
    let (_, left) = ran.text.split_once("Left for you").unwrap();
    let old = "Version 1.x does not know this command and does not need these files: then go on with the next step.";
    let order = [" remove --apply", old, "Only after that, delete"];
    let find = |words: &str| {
        left.find(words)
            .unwrap_or_else(|| panic!("{words}: {left}"))
    };
    assert!(order.map(find).is_sorted(), "{left}");
}
