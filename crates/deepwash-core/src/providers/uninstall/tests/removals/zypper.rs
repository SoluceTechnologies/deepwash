use super::fixtures::Removals;
use crate::applications::Source;
use crate::journal::Outcome;

const RPM: &str = "case \" $* \" in
  *' --all '*) while read -r name rest; do printf 'installed\\t%s\\n' \"$name\"; done < installed;;
  *' --query '*) printf 'draw.x86_64\\t1-1\\ntool.noarch\\t2-1\\n';;
  *' tool.noarch'*) exit 0;;
  *) printf 'error: Failed dependencies:\\n\\tdraw is needed by (installed) tool-2-1.noarch\\n' >&2; exit 1;;
esac";
const ZYPPER: &str = "case \" $* \" in
  *' --dry-run '*) echo 'dry run' >> asked; /bin/cat answer;;
  *) printf '%s\\n' \"$*\" > order; /bin/grep -v -e '^draw' -e '^tool' installed > left; /bin/mv left installed;;
esac";

fn prepare(packages: &[(&str, &str, &str)]) -> Removals {
    let removals = Removals::of(Source::Zypper);
    removals.install("draw.x86_64", "");
    removals.install("tool.noarch", "library");
    removals.install("more.noarch", "library");
    let count = packages.len();
    let entries = packages.iter().map(|(name, edition, arch)| {
        format!(
            "<solvable type=\"package\" name=\"{name}\" edition=\"{edition}\" arch=\"{arch}\"/>"
        )
    });
    let entries: String = entries.collect();
    removals.append(
        "answer",
        &format!("<install-summary packages-to-change=\"{count}\"><to-remove>{entries}</to-remove></install-summary>\n"),
    );
    removals.system.add_rpm(RPM);
    removals.system.add_system_program("zypper", ZYPPER);
    removals
}

fn choose_account(removals: &mut Removals, is_administrator: bool) {
    removals
        .workshop
        .owner_tools
        .act_as_the_administrator(is_administrator);
}

#[test]
fn zypper_removes_what_rpm_named_when_both_agree() {
    for is_administrator in [false, true] {
        let mut removals = prepare(&[("draw", "1-1", "x86_64"), ("tool", "2-1", "noarch")]);
        choose_account(&mut removals, is_administrator);
        removals.workshop.plan = removals.scan();
        assert_eq!(removals.system.read("asked"), "");
        let applied = removals.apply_plan(&["draw.x86_64"]);
        let id = removals.identify("draw.x86_64");
        assert_eq!(*applied.outcome(&id), Outcome::Removed);
        assert_eq!(removals.system.read("asked"), "dry run\n");
        assert_eq!(
            removals.system.read("order"),
            "--non-interactive --disable-repositories remove --no-clean-deps --name draw.x86_64\n"
        );
    }
}

#[test]
fn another_answer_of_zypper_than_the_one_of_rpm_refuses_the_item() {
    for is_administrator in [false, true] {
        for packages in [
            [("draw", "1-1", "x86_64"), ("tool", "2-2", "noarch")].as_slice(),
            &[("draw", "1-1", "x86_64")],
            &[
                ("draw", "1-1", "x86_64"),
                ("more", "1-1", "noarch"),
                ("tool", "2-1", "noarch"),
            ],
        ] {
            let mut removals = prepare(packages);
            choose_account(&mut removals, is_administrator);
            let applied = removals.apply(&["draw.x86_64"]);
            let why = applied.explain_skip(&removals.identify("draw.x86_64"));
            assert!(why.contains("so nothing was removed"), "{why}");
            assert_eq!(removals.system.read("order"), "");
        }
    }
}
