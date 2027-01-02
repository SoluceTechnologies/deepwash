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
        "while read -r name rest; do printf 'installed\\t%s\\n' \"$name\"; done < installed; printf 'installed\\trpm.x86_64\\n'",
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

#[test]
fn dnf_says_that_a_plugin_may_add_something() {
    let item = prepare().find("draw.x86_64");
    let too = item.details.iter().find(|(name, _)| name == "May go too");
    assert!(too.unwrap().1.contains("plugin"));
}

#[test]
fn settings_that_this_account_cannot_read_make_the_application_not_available() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    use crate::safety::tests::fixtures::report_not_run;

    for closed in ["etc/dnf/dnf.conf", "etc/dnf/plugins"] {
        let removals = prepare();
        let folder = removals.system.in_root("etc/dnf/plugins");
        fs::create_dir_all(&folder).unwrap();
        fs::write(removals.system.in_root("etc/dnf/dnf.conf"), "").unwrap();
        assert_eq!(removals.explain("draw.x86_64"), "");
        let closed = removals.system.in_root(closed);
        fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
        if fs::File::open(&closed).is_ok() {
            return report_not_run("this account reads every file");
        }
        let why = removals.explain("draw.x86_64");
        fs::set_permissions(&closed, Permissions::from_mode(0o700)).unwrap();
        assert!(why.contains(closed.to_str().unwrap()), "{why}");
        assert!(why.contains("sudo dnf remove"), "{why}");
    }
}
