use super::fixtures::{APT, Removals};
use super::{flatpaks, snaps};
use crate::applications::Source;
use crate::exec::owner_fixtures::REFUSING_SUDO;
use crate::journal::Outcome;
use crate::model::{Risk, State};

#[test]
fn a_removal_that_takes_a_protected_package_is_refused() {
    let removals = Removals::with_apt();
    removals
        .install("draw", "")
        .install("base", "library needed");
    removals.install("paint", "").install("gdm3", "library");
    removals.needs("base", "draw").needs("gdm3", "paint");
    let why = removals.explain("draw");
    assert!(why.contains("'base'") && why.contains("system needs it"));
    let why = removals.explain("paint");
    assert!(
        why.contains("'gdm3'") && why.contains("login page"),
        "{why}"
    );
}

#[test]
fn a_package_that_became_protected_since_the_scan_stays() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("base", "library");
    removals.needs("base", "draw");
    removals.workshop.plan = removals.scan();
    let installed = removals.system.root.join("installed");
    std::fs::write(installed, "draw 1.0 \nbase 1.0 library needed\n").unwrap();
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_skip(&removals.identify("draw"));
    assert!(why.contains("'base'"), "{why}");
    assert_eq!(removals.count_runs(), 0);
}

#[test]
fn a_package_that_is_not_in_the_list_is_refused() {
    let removals = Removals::with_apt();
    removals.install("draw", "");
    removals.append("goes/draw", "stranger 1.0\n");
    removals.system.add_system_program(
        "apt-get",
        "echo '0 upgraded, 0 newly installed, 2 to remove and 0 not upgraded.'
        echo 'Remv draw [1.0]'; echo 'Remv stranger [1.0]'",
    );
    let why = removals.explain("draw");
    assert!(why.contains("'stranger'"), "{why}");
}

#[test]
fn an_answer_that_changes_more_or_cannot_be_read_offers_nothing() {
    for (answer, expected) in [
        (
            "0 upgraded, 1 newly installed, 1 to remove and 0 not upgraded.
Remv draw [1.0]
Inst draw:i386 (1.0)",
            "also install",
        ),
        ("Remv draw [1.0]", "another form"),
        ("", "empty or was cut"),
    ] {
        let removals = Removals::with_apt();
        removals.install("draw", "");
        let script = format!("printf '%s' '{answer}'; [ -z '{answer}' ] || echo");
        removals.system.add_system_program("apt-get", &script);
        let why = removals.explain("draw");
        assert!(why.contains(expected), "{why}");
    }
}

#[test]
fn a_package_name_with_an_option_form_is_refused() {
    for name in ["--purge", "-y", "draw+", "a b", "draw;id", "^draw$", "*"] {
        let removals = Removals::with_apt();
        removals.install(&name.replace(' ', "_"), "");
        let item = removals.scan().items.remove(0);
        let is_a_good_name = name == "draw+";
        assert_eq!(item.state == State::Available, is_a_good_name, "{name}");
        let asked = removals.system.read("asked");
        assert!(asked.is_empty() || is_a_good_name, "{name}: {asked}");
    }
}

#[test]
fn a_locked_package_database_is_a_failure_with_its_cause() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "");
    removals.workshop.plan = removals.scan();
    let script = super::fixtures::APT.replace(
        "echo \"$name\" >> order",
        "echo 'E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 7 (apt)' >&2; exit 100",
    );
    removals.system.add_system_program("apt-get", &script);
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_failure(&removals.identify("draw"));
    assert!(why.contains("code 100") && why.contains("held by process 7"));
    assert!(removals.system.read("installed").contains("draw"));
}

#[test]
fn without_a_terminal_a_refused_sudo_prints_the_command() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("draw-data", "library");
    removals.needs("draw-data", "draw");
    removals.system.add_system_program("sudo", REFUSING_SUDO);
    let applied = removals.apply(&["draw"]);
    let why = applied.explain_skip(&removals.identify("draw"));
    for part in [
        "To do it yourself, run: sudo ",
        "apt-get --assume-yes",
        "remove -- draw:native (it removes draw:native, draw-data)",
    ] {
        assert!(why.contains(part), "{why}");
    }
    assert_eq!(removals.count_runs(), 0);
}

#[test]
fn pacman_removes_one_package_or_none() {
    let removals = Removals::of(Source::Pacman);
    removals.install("draw", "").install("paint", "");
    removals.system.add_system_program(
        "pacman",
        "printf '%s\\n' \"$*\" >> asked; for name; do :; done
        [ \"$name\" = draw ] && echo 'draw 1.0' && exit 0
        echo 'error: failed to prepare transaction (could not satisfy dependencies)' >&2; exit 1",
    );
    assert_eq!(removals.explain("draw"), "");
    let why = removals.explain("paint");
    assert!(why.contains("could not satisfy dependencies"), "{why}");
}

#[test]
fn a_failed_removal_says_that_it_may_be_half_done() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "");
    let script = super::fixtures::APT.replace(
        "esac",
        "esac\ncase \" $* \" in *' --simulate '*) ;; *) exit 1;; esac",
    );
    removals.system.add_system_program("apt-get", &script);
    let applied = removals.apply(&["draw"]);
    let outcome = applied.outcome(&removals.identify("draw"));
    assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
}

#[test]
fn a_manager_that_says_done_while_the_application_stays_is_a_failure() {
    let apt = APT.replace("/bin/mv left installed", "/bin/rm left");
    let mut removals = Removals::with_apt();
    removals.system.add_system_program("apt-get", &apt);
    removals.install("draw", "");
    let mut flatpak = flatpaks::prepare(".local/share/flatpak");
    flatpak.system.add_user_program("flatpak", "exit 0");
    let mut snap = snaps::prepare();
    let script = "[ \"$1\" = list ] && /bin/cat list; exit 0";
    snap.system.add_system_program("snap", script);
    for (removals, name) in [
        (&mut removals, "draw"),
        (&mut flatpak, flatpaks::REFERENCE),
        (&mut snap, "draw"),
    ] {
        let applied = removals.apply(&[name]);
        let why = applied.explain_failure(&removals.identify(name));
        assert!(why.contains("still installed"), "{name}: {why}");
    }
}

#[test]
fn a_package_that_takes_a_part_of_ubuntu_says_so() {
    let removals = Removals::with_apt();
    removals
        .install("draw", "")
        .install("ubuntu-minimal", "library");
    removals.needs("ubuntu-minimal", "draw");
    let item = removals.find("draw");
    assert_eq!(item.risk, Risk::Data);
    let mut reasons = item.list_reasons_not_ticked();
    assert!(reasons.any(|reason| reason.contains("'ubuntu-minimal'")));
    let starts = item.details.last().unwrap();
    assert_eq!(starts.0, "Starts");
}
