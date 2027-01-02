use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use super::fixtures::{MadeUpSystem, OLD_PACKAGE, make_folder, plant_snap, read_words};
use crate::exec::owner::{NotOffered, OwnerFolders, OwnerTools, SystemPrograms};
use crate::exec::probe::{ProbeError, Program, find_for_root};
use crate::model::{CancelToken, OwnerCommand};
use crate::safety::System;

const ARCHIVES: &str = "var/cache/apt/archives";

fn prepare_apt() -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root(ARCHIVES), 10);
    system
}

#[test]
fn an_administrator_program_is_never_taken_from_path() {
    let system = prepare_apt();
    system.add_user_program("apt-get", "true > started");
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NoProgram)
    );
    let program = system.add_system_program("apt-get", "exit 0");
    let target = system.offer_only(OwnerCommand::AptClean);
    assert_eq!(read_words(&target)[1], program.to_str().unwrap());
}

#[test]
fn an_administrator_program_that_others_may_change_is_not_used() {
    let system = prepare_apt();
    let program = system.add_system_program("apt-get", "exit 0");
    let folder = program.parent().unwrap();
    for changeable in [program.as_path(), folder, &system.root] {
        for mode in [0o775, 0o757] {
            fs::set_permissions(changeable, Permissions::from_mode(mode)).unwrap();
            let answer = system.offer(OwnerCommand::AptClean);
            assert_eq!(answer, Err(NotOffered::NoProgram), "{changeable:?}");
        }
        fs::set_permissions(changeable, Permissions::from_mode(0o755)).unwrap();
    }
    system.offer_only(OwnerCommand::AptClean);
}

#[test]
fn a_link_of_the_system_is_followed_and_one_that_leads_outside_is_not() {
    let system = prepare_apt();
    let real = system.add_program("usr/lib", "apt-get", "exit 0");
    make_folder(&system.in_root("usr/bin"));
    let link = system.in_root("usr/bin/apt-get");
    symlink(&real, &link).unwrap();
    system.offer_only(OwnerCommand::AptClean);
    fs::set_permissions(&real, Permissions::from_mode(0o777)).unwrap();
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NoProgram)
    );
    fs::remove_file(&link).unwrap();
    let outside = MadeUpSystem::new().add_system_program("apt-get", "exit 0");
    symlink(outside, &link).unwrap();
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NoProgram)
    );
}

#[test]
fn a_command_without_its_folder_names_it() {
    let system = MadeUpSystem::new();
    system.add_system_program("apt-get", "exit 0");
    assert_eq!(
        system.offer(OwnerCommand::AptClean),
        Err(NotOffered::NoPlace(system.in_root(ARCHIVES)))
    );
}

#[test]
fn a_question_that_fails_is_not_an_empty_answer() {
    let system = MadeUpSystem::new();
    plant_snap(&system);
    system.add_system_program("snap", "echo 'cannot talk to snapd' >&2; exit 1");
    let answer = system.offer(OwnerCommand::SnapOldRevisions);
    let Err(NotOffered::Unknown(reason)) = answer else {
        panic!("{answer:?}");
    };
    assert!(reason.contains("cannot talk to snapd"), "{reason}");
}

#[test]
fn a_question_has_fixed_arguments_and_a_clean_environment() {
    let system = MadeUpSystem::new();
    let cache = system.in_root("var/cache/pacman/pkg");
    system.fill(&cache, 10);
    system.add_system_program(
        "paccache",
        &format!("echo \"$@\" > asked; /usr/bin/env > variables; {OLD_PACKAGE}"),
    );
    let target = system.offer_only(OwnerCommand::PacmanCache);
    let expected = format!(
        "--dryrun --verbose --nocolor --cachedir {}\n",
        cache.display()
    );
    assert_eq!(system.read("asked"), expected);
    let variables = system.read("variables");
    let is_expected = |line: &str| {
        let name = line.split('=').next().unwrap();
        let usual = ["HOME", "LOGNAME", "TMPDIR", "USER", "PATH", "LC_ALL"];
        usual.contains(&name) || ["PWD", "OLDPWD", "SHLVL", "_"].contains(&name)
    };
    assert!(variables.lines().all(is_expected), "{variables}");
    assert!(variables.contains("LC_ALL=C.UTF-8\n"), "{variables}");
    let search_path = variables.lines().find(|line| line.starts_with("PATH="));
    assert!(!search_path.unwrap().contains("user-bin"), "{variables}");
    assert_eq!(read_words(&target)[2], "--remove");
}

#[test]
fn a_root_login_is_told_which_program_others_can_change() {
    let system = MadeUpSystem::new();
    system.fill(&system.in_home(".cache/uv"), 10);
    let program = system.add_user_program("uv", "exit 0");
    let mut tools = system.tools();
    tools.is_administrator = true;
    let explain = |tools: &OwnerTools| {
        let folders = OwnerFolders {
            home: &system.home,
            local_data: &system.home,
        };
        let command = OwnerCommand::UvCacheClean;
        let offers = tools.offer(command, System::CURRENT, &folders, &CancelToken::new());
        offers.unwrap().remove(0).why_it_cannot_run
    };
    assert_eq!(explain(&tools), None);
    fs::set_permissions(&program, Permissions::from_mode(0o775)).unwrap();
    let reason = explain(&tools).unwrap();
    assert!(reason.contains(program.to_str().unwrap()), "{reason}");
    tools.is_administrator = false;
    assert_eq!(explain(&tools), None);
}

#[test]
fn a_computer_without_a_snap_is_asked_nothing() {
    let system = MadeUpSystem::new();
    system.add_system_program("snap", "true > asked");
    let snaps = system.in_root("var/lib/snapd/snaps");
    let answer = system.offer(OwnerCommand::SnapOldRevisions);
    assert_eq!(answer, Err(NotOffered::NoPlace(snaps.clone())));
    make_folder(&snaps.join("partial"));
    let answer = system.offer(OwnerCommand::SnapOldRevisions);
    assert_eq!(answer, Err(NotOffered::NothingToDo));
    assert!(!system.root.join("asked").exists());
}

#[test]
fn root_starts_no_program_that_a_link_takes_out_of_the_system() {
    let system = MadeUpSystem::new();
    let link = system.in_root("usr/bin/dpkg-query");
    make_folder(link.parent().unwrap());
    let programs = SystemPrograms::in_folder(&system.root);
    let find = || find_for_root(Program::DpkgQuery, &programs);
    assert!(matches!(find(), Err(ProbeError::NotInstalled { .. })));
    for folder in ["home", "home/zoe", "opt", "etc", "usr/lib"] {
        make_folder(&system.in_root(folder));
    }
    for folder in ["home/zoe/bin", "opt/tools", "etc/alternatives"] {
        let program = system.add_program(folder, "dpkg-query", "true > started");
        symlink(&program, &link).unwrap();
        assert!(programs.is_changed_only_by_the_administrator(&link));
        let refused = find().unwrap_err().to_string();
        assert!(refused.contains("as root"), "{refused}");
        fs::remove_file(&link).unwrap();
    }
    let program = system.add_program("usr/lib/dpkg", "dpkg-query", "true");
    let step = system.in_root("etc/alternatives/dpkg-query");
    fs::remove_file(&step).unwrap();
    symlink(&program, &step).unwrap();
    symlink(&step, &link).unwrap();
    assert_eq!(find().unwrap(), link);
}
