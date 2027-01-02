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
        no.text.contains("installed with apt. Runs: sudo"),
        "{}",
        no.text
    );
    assert!(
        no.text.contains("/usr/bin/dpkg --remove deepwash"),
        "{}",
        no.text
    );
    assert!(!no.text.contains(QUESTION_OF_SUDO), "{}", no.text);
    for told in ["for every account of this computer", "sudo rm -r /root/"] {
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
