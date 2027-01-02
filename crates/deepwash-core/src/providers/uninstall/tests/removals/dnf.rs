use std::path::Path;

use super::fixtures::Removals;
use crate::applications::Source;
use crate::journal::Outcome;

const DNF: &str = "case \" $* \" in
  *' --store='*) ;;
  *) printf '%s\\n' \"$*\" > order; : > installed; exit 0;;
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
fn dnf_removes_by_name_and_reads_no_file_of_the_account() {
    let mut removals = prepare();
    let applied = removals.apply(&["draw.x86_64"]);
    let id = removals.identify("draw.x86_64");
    assert_eq!(*applied.outcome(&id), Outcome::Removed);
    let command = "--setopt=clean_requirements_on_remove=False --disable-repo=* --assumeyes remove draw.x86_64";
    assert_eq!(removals.system.read("order").trim_end(), command);
    let with_sudo = removals.system.read("sudo.log");
    let with_sudo: Vec<&str> = with_sudo.lines().collect();
    assert_eq!(with_sudo.len(), 2, "{with_sudo:?}");
    assert_eq!(with_sudo[0], "-n -v");
    assert!(with_sudo[1].ends_with(command));
    for folder in removals.system.read("folders").lines() {
        assert!(!with_sudo[1].contains(folder) && !Path::new(folder).exists());
    }
}

#[test]
fn another_transaction_than_the_shown_one_refuses_the_item() {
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
        assert_eq!(removals.count_runs(), 0, "{stored}");
    }
}
