use std::fs;
use std::path::PathBuf;
use std::slice::from_ref;
use std::sync::Arc;

use super::fixtures::{Found, Workshop, collect, write_aged_file};
use super::records::{NPM, PNPM};
use super::workspaces::{PACKAGES, write_npm_workspace, write_pnpm_workspace};
use crate::platform::questions::WatchedPlace;
use crate::platform::{Dirs, Mount, Mounts};
use crate::providers::projects::{DefaultRoots, ProjectGuard, Projects, find_default_roots};
use crate::providers::remote_way::leads_to_a_remote_mount;
use crate::safety::Guard;
use crate::safety::tests::fixtures::{
    create_mount_table, create_mount_table_with_servers, link_to_folder,
};
use crate::sanitize::escape_text;
use crate::scan::Walker;

fn scan_beside_servers(workshop: &Workshop, mounted: &[&str]) -> Found {
    let mounted: Vec<PathBuf> = mounted.iter().map(|place| workshop.path(place)).collect();
    let watched: Vec<WatchedPlace> = mounted
        .iter()
        .map(|place| WatchedPlace::start(place))
        .collect();
    let projects = Projects {
        walker: start_walker(create_mount_table_with_servers(&mounted)),
        ..workshop.projects(&[workshop.path("")], &[])
    };
    let found = collect(&projects);
    for place in watched {
        place.assert_never_asked();
    }
    found
}

#[test]
fn a_server_beside_projects_is_named_and_never_asked() {
    let workshop = Workshop::new();
    workshop.write("server/app/Cargo.toml");
    workshop.write("free/Cargo.toml");
    workshop.write("free/target/output");
    let found = scan_beside_servers(&workshop, &["server"]);
    let server = escape_text(workshop.path("server").as_os_str());
    assert_eq!(found.notes.len(), 1, "{:?}", found.notes);
    assert!(found.notes[0].contains(&server), "{:?}", found.notes);
    assert!(found.is_incomplete);
    assert!(found.is_ticked(&workshop, "free/target"));
}

#[test]
fn build_output_that_is_or_holds_a_server_is_skipped_and_the_server_never_asked() {
    let workshop = Workshop::new();
    for project in ["on-it", "inside", "other", "free"] {
        workshop.write(&format!("{project}/Cargo.toml"));
        workshop.write(&format!("{project}/target/deep/output"));
    }
    workshop.start_repository("inside", "target/\n");
    let mounted = ["on-it/target", "other/target", "inside/target/deep"];
    let found = scan_beside_servers(&workshop, &mounted);
    for place in ["on-it/target", "other/target", "inside/target"] {
        let reason = found.explain_skip(&workshop, place);
        assert!(reason.contains("mounted"), "{reason}");
    }
    assert!(found.is_ticked(&workshop, "free/target"));
}

#[test]
fn a_server_named_like_a_project_mark_counts_and_is_never_asked() {
    let workshop = Workshop::new();
    for project in ["repository", "subversion", "cvs", "environment"] {
        workshop.write(&format!("{project}/Cargo.toml"));
        workshop.write(&format!("{project}/target/output"));
    }
    for mark in [
        "repository/.git/HEAD",
        "subversion/.svn/wc.db",
        "cvs/CVS/Entries",
        "environment/conda-meta/history",
    ] {
        workshop.write(mark);
    }
    let marks = [
        "repository/.git",
        "subversion/.svn",
        "cvs/CVS",
        "environment/conda-meta",
    ];
    let found = scan_beside_servers(&workshop, &marks);
    for project in ["repository", "subversion", "cvs"] {
        let target = format!("{project}/target");
        assert!(!found.is_ticked(&workshop, &target), "{project}");
    }
    assert!(!found.is_offered(&workshop, "environment/target"));
}

fn start_walker(mounts: Arc<Mounts>) -> Arc<Walker> {
    Arc::new(Walker::new(Some(4), mounts).unwrap())
}

#[test]
fn an_install_record_on_a_server_covers_nothing_and_is_never_asked() {
    for (write_workspace, record, server) in [
        (
            write_npm_workspace as fn(&Workshop, &str),
            NPM,
            "mono/node_modules",
        ),
        (write_pnpm_workspace, PNPM, "mono/node_modules"),
        (write_pnpm_workspace, PNPM, "mono/node_modules/.pnpm"),
    ] {
        let workshop = Workshop::new();
        write_workspace(&workshop, record);
        assert!(workshop.scan().is_ticked(&workshop, PACKAGES));

        let server = workshop.path(server);
        let watched = WatchedPlace::start(&server);
        let projects = Projects {
            walker: start_walker(create_mount_table_with_servers(from_ref(&server))),
            ..workshop.projects(&[workshop.path("")], &[])
        };
        let found = collect(&projects);
        watched.assert_never_asked();
        assert!(!found.is_ticked(&workshop, PACKAGES), "{server:?}");
    }
}

#[test]
fn mounted_packages_of_a_workspace_member_are_skipped_and_never_asked() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    let found = scan_beside_servers(&workshop, &[PACKAGES]);
    let reason = found.explain_skip(&workshop, PACKAGES);
    assert!(reason.contains("mounted"), "{reason}");
}

#[test]
fn the_guard_asks_no_server_beside_an_item() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    workshop.write("app/server/file");
    workshop.write("nas/file");
    let found = workshop.scan();
    let mounted = ["app/server", "nas"].map(|place| workshop.path(place));
    let watched = mounted.clone().map(|place| WatchedPlace::start(&place));
    let guard = ProjectGuard {
        walker: start_walker(create_mount_table_with_servers(&mounted)),
        ..workshop.guard()
    };
    guard.still_ok(found.get(&workshop, "app/target")).unwrap();
    for place in watched {
        place.assert_never_asked();
    }
}

#[test]
fn a_repository_whose_history_is_on_a_server_vouches_for_nothing() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    workshop.start_repository("app", "target/\n");
    let item = workshop.scan().get(&workshop, "app/target").clone();
    workshop.ask_guard(&item).unwrap();

    let server = workshop.path("app/.git");
    let mounts = create_mount_table_with_servers(from_ref(&server));
    let projects = Projects {
        walker: start_walker(Arc::clone(&mounts)),
        ..workshop.projects(&[workshop.path("")], &[])
    };
    assert!(!collect(&projects).is_ticked(&workshop, "app/target"));
    let guard = ProjectGuard {
        walker: start_walker(mounts),
        ..workshop.guard()
    };
    let reason = guard.still_ok(&item).unwrap_err();
    assert!(reason.contains("may never answer"), "{reason}");
}

fn find_roots(workshop: &Workshop, mounts: Arc<Mounts>) -> DefaultRoots {
    let dirs = Dirs {
        home: workshop.home.clone(),
        config: PathBuf::new(),
        state: PathBuf::new(),
        cache: PathBuf::new(),
    };
    find_default_roots(&dirs, &start_walker(mounts))
}

#[test]
fn a_server_in_the_home_is_named_and_never_asked() {
    let workshop = Workshop::new();
    let home = &workshop.home;
    for file in [
        "server/app/Cargo.toml",
        "clients/nas/Cargo.toml",
        "clients/shop/Cargo.toml",
        ".hidden/Cargo.toml",
    ] {
        write_aged_file(&home.join(file), "", 1);
    }
    fs::create_dir_all(home.join("server/code")).unwrap();
    link_to_folder(&home.join("server/code"), &home.join("Code"));
    let servers = ["server", "clients/nas", ".hidden"].map(|name| home.join(name));
    let watched = servers.clone().map(|place| WatchedPlace::start(&place));

    let roots = find_roots(&workshop, create_mount_table_with_servers(&servers));

    for place in watched {
        place.assert_never_asked();
    }
    assert_eq!(roots.folders, [home.join("clients")]);
    let named = ["Code", "clients/nas", "server"].map(|name| home.join(name));
    assert_eq!(roots.mounts_left_out, named);

    let projects = Projects {
        mounts_left_out: roots.mounts_left_out,
        ..workshop.projects(&roots.folders, &[])
    };
    let found = collect(&projects);
    assert_eq!(found.notes.len(), 3, "{:?}", found.notes);
    assert!(found.is_incomplete);
}

#[test]
fn a_local_disk_in_the_home_is_still_a_usual_folder() {
    let workshop = Workshop::new();
    let home = &workshop.home;
    fs::create_dir_all(home.join("Projects")).unwrap();
    write_aged_file(&home.join("data/app/Cargo.toml"), "", 1);
    let disks = ["Projects", "data"].map(|name| home.join(name));
    let roots = find_roots(&workshop, create_mount_table(&disks));
    assert_eq!(roots.folders, disks);
    assert!(roots.mounts_left_out.is_empty());
}

#[test]
fn a_link_to_a_disk_below_an_automount_is_followed_once_the_disk_is_there() {
    let workshop = Workshop::new();
    let home = &workshop.home;
    let automount = home.with_file_name("misc");
    let disk = automount.join("usb");
    fs::create_dir_all(disk.join("Projects")).unwrap();
    link_to_folder(&disk.join("Projects"), &home.join("Projects"));
    let mounts = vec![
        Mount::on_a_local_disk("/"),
        Mount {
            is_automount: true,
            ..Mount::on_a_server(&automount)
        },
    ];
    let with_disk = [mounts.clone(), vec![Mount::on_a_local_disk(&disk)]].concat();
    let with_server = [mounts.clone(), vec![Mount::on_a_server(&disk)]].concat();
    for (mounts, is_followed) in [(with_disk, true), (with_server, false), (mounts, false)] {
        let mounts = Arc::new(Mounts::from_entries(mounts).unwrap());
        let is_something_mounted = mounts.has_mount_below(&automount);
        let is_far = leads_to_a_remote_mount(&automount, home, &mounts);
        assert_eq!(is_far, !is_something_mounted);
        let roots = find_roots(&workshop, mounts);
        let link = vec![home.join("Projects")];
        let (folders, left_out) = if is_followed {
            (link, Vec::new())
        } else {
            (Vec::new(), link)
        };
        assert_eq!((roots.folders, roots.mounts_left_out), (folders, left_out));
    }
}
