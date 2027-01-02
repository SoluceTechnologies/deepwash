use std::fs;
use std::path::Path;

use super::fixtures::MadeUpSystem;
use crate::applications::Source;
use crate::exec::owner::private_folder::PrivateFolder;
use crate::exec::owner::removal_offer::{NoRemoval, Wanted};
use crate::exec::owner::{OwnerFolders, OwnerOffer, OwnerTools};
use crate::model::{CancelToken, OwnerCommand};
use crate::safety::System;

const APT: &str = "printf '%s\\n' \"$@\" > asked
echo '0 upgraded, 0 newly installed, 1 to remove and 0 not upgraded.'
echo 'Remv draw [1.0]'";
const DNF: &str = "printf '%s\\n' \"$@\" \"home $HOME\" > asked
for name; do case $name in --store=*) folder=${name#*=};; esac; done
/bin/mkdir \"$folder/log\"; echo log > \"$folder/log/dnf5.log\"
echo '{ \"version\": \"1.0\", \"rpms\": [
  { \"nevra\": \"draw-1-1.x86_64\", \"action\": \"Remove\", \"reason\": \"User\" }] }' > \"$folder/transaction.json\"";
const RPM: &str = "printf '%s\\n' \"$*\" >> asked
case \" $* \" in
  *' --query '*) for name; do case $name in
      *.x86_64) printf '%s\\t1-1\\n' \"$name\";; esac; done; exit 0;;
  *' paint.x86_64 '*) exit 0;;
  *' zoom.x86_64 '*) needs='zoom is needed by (installed) paint-1-1.x86_64';;
  *) needs='draw is needed by (installed) zoom-1-1.x86_64';;
esac
printf 'error: Failed dependencies:\\n\\t%s\\n' \"$needs\" >&2; exit 1";
fn ask(
    system: &MadeUpSystem,
    tools: &OwnerTools,
    command: OwnerCommand,
    name: &str,
) -> Result<OwnerOffer, NoRemoval> {
    let folders = OwnerFolders {
        home: &system.home,
        local_data: &system.home,
        only_entry: None,
    };
    let wanted = Wanted {
        name: name.into(),
        installation: None,
        what_is_known: None,
    };
    let command = (command, System::CURRENT);
    tools.offer_removal(command, &wanted, &folders, &CancelToken::new())
}

fn act_as_the_administrator(system: &MadeUpSystem) -> OwnerTools {
    let mut tools = system.tools();
    tools.is_administrator = true;
    tools
}

#[test]
fn a_simulation_of_apt_knows_only_what_is_installed_and_writes_nothing() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", APT);
    for tools in [system.tools(), act_as_the_administrator(&system)] {
        let offer = ask(&system, &tools, OwnerCommand::AptRemove, "draw:native");
        let target = offer.unwrap().target;
        let asked = system.read("asked");
        let asked: Vec<&str> = asked.lines().collect();
        for option in [
            "--option=Dir::Log::Planner=/dev/null",
            "--option=Dir::Log::Solver=/dev/null",
            "--simulate",
        ] {
            assert!(asked.contains(&option), "{asked:?}");
        }
        let words = target.find_command_line().unwrap();
        for option in [
            "--option=Dir::Etc::SourceList=/dev/null",
            "--option=Dir::Etc::SourceParts=/dev/null",
            "--option=Dir::Cache::pkgcache=",
            "--option=Dir::Cache::srcpkgcache=",
            "--option=DPkg::Lock::Timeout=0",
            "--option=APT::Solver=internal",
            "--option=APT::Planner=internal",
            "--option=APT::Get::allow-remove-essential=false",
        ] {
            assert!(words.iter().any(|word| word == option), "{words:?}");
        }
        let program = words.iter().position(|word| word.ends_with("apt-get"));
        assert!(
            asked.ends_with(
                &words[program.unwrap() + 1..]
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            )
        );
    }
}

#[test]
fn dnf_stores_its_transaction_in_a_private_folder_that_is_gone_afterwards() {
    let system = MadeUpSystem::new();
    system.add_system_program("dnf5", DNF);
    let offer = ask_dnf(&system).unwrap();
    assert_eq!(offer.what_goes, ["draw.x86_64 1-1"]);
    let asked = system.read("asked");
    let asked: Vec<&str> = asked.lines().collect();
    let store = asked
        .iter()
        .find_map(|option| option.strip_prefix("--store="));
    let folder = store.unwrap();
    assert!(Path::new(folder).is_absolute());
    assert!(!Path::new(folder).exists());
    assert_eq!(asked[0], format!("--setopt=logdir={folder}/log"));
    assert_eq!(asked[1], format!("--setopt=cachedir={folder}/cache"));
    assert!(
        asked.contains(&format!("home {folder}").as_str()),
        "{asked:?}"
    );
    assert!(asked.contains(&"--no-plugins") && asked.contains(&"--setopt=tsflags=test"));
    let words = offer.target.find_command_line().unwrap();
    let end = ["--disable-repo=*", "--assumeyes", "remove", "draw.x86_64"];
    assert!(words.ends_with(&end.map(str::to_string)), "{words:?}");
}

#[test]
fn a_dnf_that_stores_nothing_offers_nothing() {
    for (script, is_gone) in [
        ("echo 'Nothing to do.'", true),
        ("echo 'Removed: draw'", false),
        ("echo 'Unknown argument \"--store\"' >&2; exit 2", false),
    ] {
        let system = MadeUpSystem::new();
        system.add_system_program("dnf5", script);
        let refused = ask_dnf(&system).map(|offer| offer.what_goes).unwrap_err();
        assert_eq!(refused == NoRemoval::NotInstalled, is_gone, "{refused:?}");
    }
}

fn ask_dnf(system: &MadeUpSystem) -> Result<OwnerOffer, NoRemoval> {
    let command = OwnerCommand::DnfRemove;
    ask(system, &system.tools(), command, "draw.x86_64")
}

#[test]
fn a_private_folder_belongs_to_this_account_only_and_goes_with_its_contents() {
    use std::os::unix::fs::PermissionsExt;

    for is_administrator in [false, true] {
        let folder = PrivateFolder::make(is_administrator).unwrap();
        let path = folder.path().to_path_buf();
        let rights = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(rights & 0o777, 0o700);
        fs::write(path.join("log"), "").unwrap();
        drop(folder);
        assert!(!path.exists());
    }
}

#[test]
fn the_list_of_opensuse_comes_from_rpm_for_every_account() {
    let system = MadeUpSystem::new();
    system.add_system_program("zypper", "true > zypper-was-asked");
    system.add_rpm(RPM);
    for tools in [system.tools(), act_as_the_administrator(&system)] {
        let offer = ask(&system, &tools, OwnerCommand::ZypperRemove, "draw.x86_64");
        let goes = ["draw.x86_64 1-1", "paint.x86_64 1-1", "zoom.x86_64 1-1"];
        assert_eq!(offer.unwrap().what_goes, goes);
    }
    let asked = system.read("asked");
    let only_reads = |line: &str| {
        line.starts_with("--erase --test -- ") || line.starts_with("--query --queryformat ")
    };
    assert!(asked.lines().all(only_reads), "{asked}");
    assert!(!system.root.join("zypper-was-asked").exists());
}

#[test]
fn an_rpm_that_repeats_itself_or_says_something_else_offers_nothing() {
    for script in [
        "printf 'error: Failed dependencies:\\n\\tx is needed by (installed) draw-1-1.x86_64\\n' >&2; exit 1",
        "echo 'error: \"draw.x86_64\" specifies multiple packages' >&2; exit 1",
        "exit 3",
        "echo other.x86_64",
    ] {
        let system = MadeUpSystem::new();
        system.add_system_program("zypper", "exit 1");
        system.add_rpm(script);
        let refused = ask(
            &system,
            &system.tools(),
            OwnerCommand::ZypperRemove,
            "draw.x86_64",
        );
        assert!(matches!(refused, Err(NoRemoval::Unknown(_))), "{script}");
    }
}

#[test]
fn a_cleaning_command_is_never_offered_as_a_removal_nor_the_reverse() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", APT);
    let refused = ask(
        &system,
        &system.tools(),
        OwnerCommand::AptClean,
        "draw:native",
    );
    assert!(matches!(refused, Err(NoRemoval::NoProgram(_))));
    assert!(system.offer(OwnerCommand::AptRemove).is_err());
    assert!(!system.root.join("asked").exists());
}

#[test]
fn rpm_is_never_started_without_the_database_of_the_system() {
    let system = MadeUpSystem::new();
    system.add_system_program("zypper", "exit 1");
    system.add_rpm("echo written > made-by-rpm");
    fs::remove_file(system.in_root("usr/lib/sysimage/rpm/rpmdb.sqlite")).unwrap();
    let tools = system.tools();
    let refused = ask(&system, &tools, OwnerCommand::ZypperRemove, "draw.x86_64");
    assert!(
        matches!(refused, Err(NoRemoval::Unknown(_))),
        "{:?}",
        refused.err()
    );
    for source in [Source::Dnf, Source::Zypper] {
        let listed = tools.list_installed_packages(source, &CancelToken::new());
        assert!(listed.is_err());
    }
    assert!(!system.root.join("made-by-rpm").exists());
}

#[test]
fn a_question_of_root_gets_the_home_of_root_and_one_of_a_person_gets_no_home() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", &format!("echo \"$HOME\" > home\n{APT}"));
    let ask_as = |tools: &OwnerTools| ask(&system, tools, OwnerCommand::AptRemove, "draw:native");
    let mut root = act_as_the_administrator(&system);
    for (tools, home) in [
        (&root, system.in_root("root")),
        (&system.tools(), system.in_root("")),
    ] {
        ask_as(tools).unwrap();
        assert_eq!(Path::new(system.read("home").trim()), home);
    }
    fs::remove_file(system.root.join("asked")).unwrap();
    root.entry_of_root = None;
    assert!(matches!(ask_as(&root), Err(NoRemoval::Unknown(_))));
    assert!(!system.root.join("asked").exists());
}

#[test]
fn root_is_offered_no_removal_with_a_program_of_a_person() {
    let system = MadeUpSystem::new();
    system.add_user_program("flatpak", "true > asked");
    let folders = OwnerFolders {
        home: &system.home,
        local_data: &system.home,
        only_entry: None,
    };
    let wanted = Wanted {
        name: "org.acme.Draw/x86_64/stable".into(),
        installation: Some("/home/zoe/.local/share/flatpak".into()),
        what_is_known: Some("draw".into()),
    };
    let command = (OwnerCommand::FlatpakUninstallOfTheUser, System::CURRENT);
    let ask_as =
        |tools: &OwnerTools| tools.offer_removal(command, &wanted, &folders, &CancelToken::new());
    assert!(ask_as(&system.tools()).is_ok());
    let refused = ask_as(&act_as_the_administrator(&system));
    assert!(matches!(refused, Err(NoRemoval::Unknown(_))));
}

#[test]
fn a_removal_without_a_sudo_to_trust_says_why_it_cannot_run() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", APT);
    let offer = ask(
        &system,
        &system.tools(),
        OwnerCommand::AptRemove,
        "draw:native",
    );
    let why = offer.unwrap().why_it_cannot_run.unwrap();
    assert!(why.contains("no sudo"), "{why}");
    assert!(!why.contains("-H"), "{why}");
}
