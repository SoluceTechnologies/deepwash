use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::fixtures::{GateOptions, TemporaryHome, link_to_folder, read_cleared_path};
use crate::model::FileIdentity;
use crate::platform::questions::WatchedPlace;
use crate::platform::{ServedMount, metadata};
use crate::safety::comparable_path::ComparablePath;
use crate::safety::disk_place::{DiskIdentity, DiskPlace};
use crate::safety::forbidden_folder::{ForbiddenFolder, Overlap, Reach};
use crate::safety::system::System;
use crate::safety::unasked_mount::{ServedMounts, ServedMountsReader};
use crate::safety::{Gate, Refusal};

const ANOTHER_DEVICE: u64 = u64::MAX;

fn describe_mount(place: &Path, device: u64) -> ServedMount {
    ServedMount {
        place: place.to_path_buf(),
        device,
        identity: [b"40".to_vec(), b"30".to_vec(), b"/data".to_vec()],
    }
}

fn find_device(place: &Path) -> u64 {
    metadata(place).unwrap().identity.volume
}

fn serve(mounts: Vec<ServedMount>) -> ServedMountsReader {
    Arc::new(move || Ok(mounts.clone()))
}

fn serve_then(
    first: Vec<ServedMount>,
    first_answers: usize,
    later: fn() -> io::Result<Vec<ServedMount>>,
) -> ServedMountsReader {
    let count = AtomicUsize::new(0);
    Arc::new(move || {
        if count.fetch_add(1, Ordering::Relaxed) < first_answers {
            Ok(first.clone())
        } else {
            later()
        }
    })
}

fn protect(path: &Path, reach: Reach, served: ServedMountsReader) -> ForbiddenFolder {
    let mut folder = ForbiddenFolder::new(System::CURRENT, path.to_path_buf(), reach);
    folder.learn_without_asking(&ServedMounts::read(served));
    folder
}

fn find_under_another_name(folder: &ForbiddenFolder, place: &DiskPlace) -> Option<Overlap> {
    let another_name = ComparablePath::new(System::CURRENT, Path::new("/mnt/all/data"));
    folder.find_overlap_on_disk(&another_name, place)
}

fn observe(path: &Path) -> DiskPlace {
    DiskPlace::observe(path, &metadata(path).unwrap()).unwrap()
}

fn make_up_place_on(device: u64) -> DiskPlace {
    let identify = |file| {
        DiskIdentity::from(FileIdentity {
            volume: device,
            file,
            created: None,
        })
    };
    DiskPlace {
        own: identify(7),
        folders_above: vec![identify(8)],
    }
}

struct Server {
    _home: TemporaryHome,
    place: PathBuf,
    data: PathBuf,
}

impl Server {
    fn create() -> Self {
        let home = TemporaryHome::new();
        let data = home.create_folder("server/data");
        Self {
            place: home.path("server"),
            data,
            _home: home,
        }
    }

    fn describe(&self) -> ServedMount {
        describe_mount(&self.place, find_device(&self.place))
    }
}

#[test]
fn the_same_folder_on_another_mount_of_the_server_is_refused_as_when_it_was_asked() {
    let server = Server::create();
    let mount = server.describe();
    for reach in [Reach::Exact, Reach::DirectContents, Reach::Subtree] {
        let unasked = protect(&server.place, reach, serve(vec![mount.clone()]));
        let asked = protect(&server.place, reach, serve(Vec::new()));
        for path in [&server.place, &server.data, &server.data.join("deep")] {
            fs::create_dir_all(path).unwrap();
            let place = observe(path);
            let expected = find_under_another_name(&asked, &place);
            assert_eq!(
                find_under_another_name(&unasked, &place),
                expected,
                "{reach:?} {path:?}"
            );
        }
        let holder = observe(server.place.parent().unwrap());
        assert_eq!(
            find_under_another_name(&unasked, &holder),
            Some(Overlap::Holds)
        );
    }
}

#[test]
fn a_server_is_asked_only_about_an_item_of_its_own_device() {
    let server = Server::create();
    let mount = server.describe();
    let watched = WatchedPlace::start(&server.place);
    let folder = protect(&server.place, Reach::Exact, serve(vec![mount]));
    let elsewhere = make_up_place_on(ANOTHER_DEVICE);
    assert_eq!(find_under_another_name(&folder, &elsewhere), None);
    watched.assert_never_asked();
}

#[test]
fn what_cannot_be_told_from_a_server_is_refused() {
    let gone = Server::create();
    let item = observe(&gone.place);
    let folder = protect(&gone.place, Reach::Exact, serve(vec![gone.describe()]));
    fs::remove_dir_all(&gone.place).unwrap();
    assert_eq!(
        find_under_another_name(&folder, &item),
        Some(Overlap::MayBe)
    );

    let changes: [fn() -> io::Result<Vec<ServedMount>>; 2] = [
        || Ok(Vec::new()),
        || Err(io::ErrorKind::PermissionDenied.into()),
    ];
    for later in changes {
        let server = Server::create();
        let reader = serve_then(vec![server.describe()], 2, later);
        let folder = protect(&server.place, Reach::Exact, reader);
        let item = observe(&server.data);
        assert_eq!(
            find_under_another_name(&folder, &item),
            Some(Overlap::MayBe)
        );
    }

    let covered = Server::create();
    let mount = describe_mount(&covered.place, ANOTHER_DEVICE);
    let folder = protect(&covered.place, Reach::Exact, serve(vec![mount]));
    let item = make_up_place_on(ANOTHER_DEVICE);
    assert_eq!(
        find_under_another_name(&folder, &item),
        Some(Overlap::MayBe)
    );
}

#[test]
fn a_server_replaced_while_the_gate_opens_is_asked_as_before() {
    let changes: [fn() -> io::Result<Vec<ServedMount>>; 3] = [
        || Ok(Vec::new()),
        || Ok(vec![describe_mount(Path::new("/another"), ANOTHER_DEVICE)]),
        || Err(io::ErrorKind::PermissionDenied.into()),
    ];
    for later in changes {
        let server = Server::create();
        let mount = describe_mount(&server.place, ANOTHER_DEVICE);
        let folder = protect(
            &server.place,
            Reach::Subtree,
            serve_then(vec![mount], 1, later),
        );
        let found = find_under_another_name(&folder, &observe(&server.data));
        assert_eq!(found, Some(Overlap::Inside));
    }
}

#[test]
fn a_link_to_the_top_of_a_server_is_learned_without_asking() {
    let server = Server::create();
    let link = server.place.with_file_name("link");
    link_to_folder(&server.place, &link);
    let mount = describe_mount(&server.place, ANOTHER_DEVICE);
    let (own, top) = (observe(&link), observe(&server.place));
    let watched = WatchedPlace::start(&server.place);
    let folder = protect(&link, Reach::Exact, serve(vec![mount]));
    watched.assert_never_asked();
    assert_eq!(find_under_another_name(&folder, &own), Some(Overlap::Same));
    let spelled = ComparablePath::new(System::CURRENT, &server.place);
    assert_eq!(
        folder.find_overlap_by_path(&spelled, &spelled),
        Some(Overlap::Same)
    );
    assert_eq!(find_under_another_name(&folder, &top), None);
}

#[test]
fn a_folder_deeper_in_a_server_is_still_asked_because_a_link_there_may_lead_back() {
    let server = Server::create();
    let precious = server.place.with_file_name("precious");
    fs::create_dir(&precious).unwrap();
    link_to_folder(&precious, &server.place.join("back"));
    let mount = describe_mount(&server.place, ANOTHER_DEVICE);
    let link = server.place.with_file_name("link");
    link_to_folder(&server.place.join("back"), &link);
    for path in [&link, &server.place.join("back")] {
        let folder = protect(path, Reach::Exact, serve(vec![mount.clone()]));
        let place = observe(&precious);
        assert_eq!(
            find_under_another_name(&folder, &place),
            Some(Overlap::Same)
        );
    }
}

#[cfg(windows)]
#[test]
fn windows_takes_the_way_up_out_of_the_target_of_a_link() {
    let server = Server::create();
    let debug = server.place.with_file_name("app/target/debug");
    fs::create_dir_all(&debug).unwrap();
    link_to_folder(&debug, &server.place.join("current"));
    let link = server.place.with_file_name("output");
    link_to_folder(&server.place.join("current").join(".."), &link);
    let real_place = fs::canonicalize(&link).unwrap();
    assert_eq!(real_place, fs::canonicalize(&server.place).unwrap());
}

#[cfg(unix)]
#[test]
fn a_way_that_goes_up_from_inside_a_server_ends_at_the_real_place() {
    let server = Server::create();
    let debug = server.place.with_file_name("app/target/debug");
    let real = debug.parent().unwrap().to_path_buf();
    fs::create_dir_all(&debug).unwrap();
    link_to_folder(&debug, &server.place.join("current"));
    let other = server.place.with_file_name("other");
    fs::create_dir(&other).unwrap();
    let real_other = real.with_file_name("other");
    fs::create_dir(&real_other).unwrap();
    let mounts = [&server.place, &other].map(|place| describe_mount(place, ANOTHER_DEVICE));
    for (way, expected) in [("current/..", &real), ("current/../../other", &real_other)] {
        let link = server
            .place
            .with_file_name("output")
            .with_extension(way.len().to_string());
        link_to_folder(&server.place.join(way), &link);
        let folder = protect(&link, Reach::Exact, serve(mounts.to_vec()));
        assert_eq!(
            find_under_another_name(&folder, &observe(expected)),
            Some(Overlap::Same),
            "{way}"
        );
    }
}

#[test]
fn the_folders_that_hold_a_server_or_a_link_to_it_are_known_without_asking() {
    let home = TemporaryHome::new();
    let server = home.create_folder("around/server");
    let holder_of_the_link = home.create_folder("links");
    let link = holder_of_the_link.join("link");
    link_to_folder(&server, &link);
    let entry = home.path("entry");
    link_to_folder(&link, &entry);
    let mount = describe_mount(&server, ANOTHER_DEVICE);
    let watched = WatchedPlace::start(&server);
    let folder = protect(&entry, Reach::Exact, serve(vec![mount]));
    watched.assert_never_asked();
    for holder in [&holder_of_the_link, &home.path("around"), &home.path("")] {
        let found = find_under_another_name(&folder, &observe(holder));
        assert_eq!(found, Some(Overlap::Holds), "{}", holder.display());
    }
}

#[test]
fn a_server_directly_inside_another_one_is_asked_as_before() {
    let server = Server::create();
    let mounts = [&server.place, &server.data].map(|place| describe_mount(place, ANOTHER_DEVICE));
    let folder = protect(&server.data, Reach::Exact, serve(mounts.into()));
    assert_eq!(
        find_under_another_name(&folder, &observe(&server.data)),
        Some(Overlap::Same)
    );
}

#[test]
fn an_item_on_another_disk_mounted_inside_a_server_is_known_by_the_folders_above() {
    let server = Server::create();
    let folder = protect(
        &server.place,
        Reach::Subtree,
        serve(vec![server.describe()]),
    );
    let item = DiskPlace {
        folders_above: observe(&server.data).folders_above,
        ..make_up_place_on(ANOTHER_DEVICE)
    };
    assert_eq!(
        find_under_another_name(&folder, &item),
        Some(Overlap::Inside)
    );
}

#[test]
fn a_server_inside_another_one_is_still_asked_because_the_way_may_be_a_link_now() {
    let server = Server::create();
    let elsewhere = server.place.with_file_name("elsewhere");
    fs::create_dir_all(elsewhere.join("inner")).unwrap();
    link_to_folder(&elsewhere, &server.place.join("way"));
    let inner = server.place.join("way/inner");
    let mounts = [&server.place, &inner].map(|place| describe_mount(place, ANOTHER_DEVICE));
    let folder = protect(&inner, Reach::Exact, serve(mounts.into()));
    let place = observe(&elsewhere.join("inner"));
    assert_eq!(
        find_under_another_name(&folder, &place),
        Some(Overlap::Same)
    );
}

#[test]
fn the_gate_opens_beside_a_server_that_never_answers() {
    let home = TemporaryHome::new();
    let server = home.create_folder("server");
    let target = home.create_folder("projects/app/target");
    let watched = WatchedPlace::start(&server);
    let open_gate = |device| {
        home.build_gate(GateOptions {
            served: Some(serve(vec![describe_mount(&server, device)])),
            ..GateOptions::default()
        })
    };
    let gate = open_gate(ANOTHER_DEVICE);
    assert_eq!(read_cleared_path(&gate, &home.describe(&target)), target);
    watched.assert_never_asked();
    let refusal = gate.check(&home.describe(&server)).unwrap_err();
    assert!(refusal.to_string().contains("server"), "{refusal}");

    let gate = open_gate(find_device(&target));
    assert_eq!(read_cleared_path(&gate, &home.describe(&target)), target);
    fs::remove_dir(&server).unwrap();
    let refusal = gate.check(&home.describe(&target)).unwrap_err().to_string();
    assert!(refusal.contains("may be another name of"), "{refusal}");
}

#[test]
fn a_protected_row_without_an_open_cache_is_not_asked_either() {
    let home = TemporaryHome::new();
    let machines = home.create_folder("VirtualBox VMs");
    let target = home.create_folder("projects/app/target");
    let watched = WatchedPlace::start(&machines);
    let gate = home.build_gate(GateOptions {
        served: Some(serve(vec![describe_mount(&machines, ANOTHER_DEVICE)])),
        ..GateOptions::default()
    });
    assert_eq!(read_cleared_path(&gate, &home.describe(&target)), target);
    watched.assert_never_asked();
}

#[test]
fn a_kept_server_is_not_asked_by_the_gate_and_keeps_what_it_cannot_tell() {
    let home = TemporaryHome::new();
    let server = home.create_folder("somewhere/server");
    let inside = home.create_folder("somewhere/server/app/target");
    let target = home.create_folder("projects/app/target");
    let open_gate = |device| {
        home.build_gate(GateOptions {
            keep: vec![server.clone()],
            served: Some(serve(vec![describe_mount(&server, device)])),
            ..GateOptions::default()
        })
    };
    let find_kept = |gate: &Gate, item: &Path| match gate.check(&home.describe(item)) {
        Ok(_) => None,
        Err(Refusal::Kept { overlap, .. }) => Some(overlap),
        Err(refusal) => panic!("{refusal}"),
    };

    let watched = WatchedPlace::start(&server);
    let gate = open_gate(ANOTHER_DEVICE);
    assert_eq!(find_kept(&gate, &target), None);
    watched.assert_never_asked();
    assert_eq!(find_kept(&gate, &inside), Some(Overlap::Inside));

    let gate = open_gate(find_device(&target));
    assert_eq!(find_kept(&gate, &target), None);
    fs::remove_dir_all(&server).unwrap();
    assert_eq!(find_kept(&gate, &target), Some(Overlap::MayBe));
}
