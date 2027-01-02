use std::path::Path;

use super::fixtures::Removals;
use crate::applications::Source;
use crate::exec::owner_fixtures::REFUSING_SUDO;
use crate::journal::Outcome;

const DNF: &str = "for last; do :; done
case \" $* \" in
  *' replay '*)
    printf '%s\\n' \"$*\" > replayed; /bin/cat \"$last/transaction.json\" > given
    : > installed; exit 0;;
esac
for option; do case $option in --store=*) folder=${option#*=};; esac; done
echo \"$folder\" >> folders
separator=
{ echo '{ \"version\": \"1.0\", \"rpms\": ['
  while read -r nevra; do
    echo \"$separator{ \\\"nevra\\\": \\\"$nevra\\\", \\\"action\\\": \\\"Remove\\\", \\\"reason\\\": \\\"User\\\" }\"
    separator=,
  done < stored
  echo ']}'; } > \"$folder/transaction.json\"";

fn prepare() -> Removals {
    let removals = Removals::of(Source::Dnf);
    removals
        .install("draw.x86_64", "")
        .install("tool.noarch", "library");
    removals.append("stored", "draw-1.0-1.x86_64\ntool-2.0-1.noarch\n");
    removals.system.add_system_program("dnf5", DNF);
    removals.system.add_system_program(
        "rpm",
        "while read -r name rest; do printf 'installed\\t%s\\n' \"$name\"; done < installed",
    );
    removals
}

#[test]
fn dnf_replays_exactly_the_transaction_that_was_compared() {
    let mut removals = prepare();
    let applied = removals.apply(&["draw.x86_64"]);
    let id = removals.identify("draw.x86_64");
    assert_eq!(*applied.outcome(&id), Outcome::Removed);
    let replayed = removals.system.read("replayed");
    let folder = removals.system.read("folders");
    let folder = folder.lines().last().unwrap();
    assert_eq!(
        replayed.trim_end(),
        format!(
            "--setopt=clean_requirements_on_remove=False --disable-repo=* --assumeyes replay {folder}"
        )
    );
    let given = removals.system.read("given");
    assert!(given.contains("draw-1.0-1.x86_64") && given.contains("tool-2.0-1.noarch"));
    assert!(!Path::new(folder).exists());
    let runs_with_sudo = removals.system.read("sudo.log");
    assert_eq!(
        runs_with_sudo.matches("dnf5").count(),
        1,
        "{runs_with_sudo}"
    );
}

#[test]
fn another_transaction_is_never_replayed() {
    for stored in [
        "draw-1.0-1.x86_64\ntool-2.0-2.noarch\n",
        "draw-1.0-1.x86_64\ntool-2.0-1.noarch\nmore-1-1.noarch\n",
        "draw-1.0-1.x86_64\n",
    ] {
        let mut removals = prepare();
        removals.install("more.noarch", "library");
        removals.workshop.plan = removals.scan();
        std::fs::write(removals.system.root.join("stored"), stored).unwrap();
        let applied = removals.apply_plan(&["draw.x86_64"]);
        let why = applied.explain_skip(&removals.identify("draw.x86_64"));
        assert!(why.contains("no longer the ones"), "{why}");
        assert!(!removals.system.root.join("replayed").exists(), "{stored}");
    }
}

#[test]
fn what_changes_between_the_guard_and_the_removal_is_never_replayed() {
    let mut removals = prepare();
    let sudo = "[ \"$2\" = -v ] && echo more-1-1.noarch >> stored && exit 0
shift 2; exec \"$@\"";
    removals.install("more.noarch", "library");
    removals.system.add_system_program("sudo", sudo);
    let applied = removals.apply(&["draw.x86_64"]);
    let why = applied.explain_skip(&removals.identify("draw.x86_64"));
    assert!(why.contains("no longer the one"), "{why}");
    assert!(!removals.system.root.join("replayed").exists());
}

#[test]
fn the_command_to_type_is_one_that_works_without_the_folder() {
    let mut removals = prepare();
    removals.system.add_system_program("sudo", REFUSING_SUDO);
    let applied = removals.apply(&["draw.x86_64"]);
    let why = applied.explain_skip(&removals.identify("draw.x86_64"));
    let command = "run: sudo dnf5 remove --no-autoremove draw.x86_64 (it removes";
    assert!(why.contains(command), "{why}");
}
