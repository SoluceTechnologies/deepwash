use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

use super::{Kind, Meta};
use crate::platform::{can_hold_my_cache, metadata, read_dir_meta};

const LONGER_THAN_A_COARSE_CLOCK_TICK: Duration = Duration::from_millis(20);
const ENTRIES_FILLING_SEVERAL_LISTING_BUFFERS: usize = 1500;

fn link_to_file(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(target, link).unwrap();
}

fn link_to_folder(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(target, link).unwrap();
}

fn list(folder: &Path) -> HashMap<OsString, Meta> {
    let mut entries = HashMap::new();
    read_dir_meta(folder, &mut |entry| {
        let entry = entry.unwrap();
        entries.insert(entry.name, entry.meta);
    })
    .unwrap();
    entries
}

fn list_error(path: &Path) -> io::Error {
    read_dir_meta(path, &mut |_| panic!("nothing should be listed")).unwrap_err()
}

#[test]
fn replaced_folder_has_another_identity() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join("replaced");
    fs::create_dir(&folder).unwrap();
    let original = metadata(&folder).unwrap().identity;
    assert_eq!(original, metadata(&folder).unwrap().identity);

    fs::remove_dir(&folder).unwrap();
    thread::sleep(LONGER_THAN_A_COARSE_CLOCK_TICK);
    fs::create_dir(&folder).unwrap();
    let replacement = metadata(&folder).unwrap().identity;

    if original.created.is_some() {
        assert_ne!(original, replacement);
    } else {
        assert_eq!(replacement.created, None);
    }
}

#[test]
fn read_dir_meta_matches_metadata() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    fs::write(&file, vec![1; 10_000]).unwrap();
    fs::create_dir(sandbox.path().join("folder")).unwrap();
    link_to_file(&file, &sandbox.path().join("link"));
    let hard_linked = sandbox.path().join("hard-linked");
    fs::write(&hard_linked, vec![1; 20_000]).unwrap();
    fs::hard_link(&hard_linked, sandbox.path().join("second-name")).unwrap();

    let entries = list(sandbox.path());

    assert_eq!(entries.len(), 5);
    for (name, listed) in entries {
        let direct = metadata(&sandbox.path().join(&name)).unwrap();
        let expected = Meta {
            links: listed.links.and(direct.links),
            owner_is_me: listed.owner_is_me.and(direct.owner_is_me),
            ..direct
        };
        assert_eq!(listed, expected, "{}", name.display());
    }
}

#[test]
fn metadata_describes_each_kind_of_entry() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    fs::write(&file, vec![1; 10_000]).unwrap();
    fs::hard_link(&file, sandbox.path().join("second-name")).unwrap();
    let link = sandbox.path().join("link");
    link_to_file(&file, &link);

    let described_file = metadata(&file).unwrap();
    let standard = fs::metadata(&file).unwrap();
    assert_eq!(described_file.kind, Kind::File);
    assert_eq!(described_file.len, 10_000);
    assert!(described_file.allocated.unwrap() > 0);
    assert_eq!(described_file.links, Some(2));
    assert_eq!(described_file.modified, standard.modified().unwrap());
    if let Ok(created) = standard.created() {
        assert_eq!(described_file.identity.created, Some(created));
    }

    assert_eq!(metadata(&link).unwrap().kind, Kind::Symlink);
    assert_eq!(metadata(sandbox.path()).unwrap().kind, Kind::Dir);
}

#[test]
fn every_way_to_look_at_a_file_tells_when_it_was_made() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    fs::write(&file, "made now").unwrap();
    let described = metadata(&file).unwrap();
    assert!(described.identity.created.is_some());

    let mut listed = Vec::new();
    read_dir_meta(sandbox.path(), &mut |entry| {
        listed.push(entry.unwrap().meta)
    })
    .unwrap();
    assert_eq!(listed[0].identity, described.identity);
    let opened = fs::File::open(&file).unwrap();
    let opened = crate::platform::describe_open_file(&opened).unwrap();
    assert_eq!(opened.identity, described.identity);
}

#[test]
fn my_own_file_belongs_to_me() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    fs::write(&file, "mine").unwrap();
    assert_eq!(metadata(&file).unwrap().owner_is_me, Some(true));
}

#[test]
fn hard_links_share_an_identity() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    fs::write(&file, "shared").unwrap();
    fs::hard_link(&file, sandbox.path().join("second-name")).unwrap();
    fs::write(sandbox.path().join("other"), "shared").unwrap();

    let entries = list(sandbox.path());
    let identity_of = |name: &str| entries[&OsString::from(name)].identity;
    assert_eq!(identity_of("file"), identity_of("second-name"));
    assert_ne!(identity_of("file"), identity_of("other"));
}

#[test]
fn large_folder_is_listed_completely() {
    let sandbox = TempDir::new().unwrap();
    for index in 0..ENTRIES_FILLING_SEVERAL_LISTING_BUFFERS {
        let name = format!("a-rather-long-file-name-{index}");
        fs::write(sandbox.path().join(name), "").unwrap();
    }
    assert_eq!(
        list(sandbox.path()).len(),
        ENTRIES_FILLING_SEVERAL_LISTING_BUFFERS
    );
}

#[test]
fn a_folder_that_changes_while_it_is_listed_gives_each_remaining_file_once() {
    let sandbox = TempDir::new().unwrap();
    let path_of = |group: &str, index: usize| {
        let name = format!("{group}-with-a-rather-long-file-name-{index}");
        sandbox.path().join(name)
    };
    for index in 0..ENTRIES_FILLING_SEVERAL_LISTING_BUFFERS {
        fs::write(path_of("kept", index), "").unwrap();
        fs::write(path_of("removed", index), "").unwrap();
    }
    let mut kept_names = Vec::new();
    let mut has_changed = false;
    read_dir_meta(sandbox.path(), &mut |entry| {
        if !has_changed {
            has_changed = true;
            for index in 0..ENTRIES_FILLING_SEVERAL_LISTING_BUFFERS {
                fs::remove_file(path_of("removed", index)).unwrap();
                fs::write(path_of("added", index), "").unwrap();
            }
        }
        match entry {
            Ok(entry) if entry.name.as_encoded_bytes().starts_with(b"kept") => {
                kept_names.push(entry.name);
            }
            Ok(_) => {}
            Err(error) => assert_eq!(error.kind(), io::ErrorKind::NotFound),
        }
    })
    .unwrap();
    assert_eq!(kept_names.len(), ENTRIES_FILLING_SEVERAL_LISTING_BUFFERS);
    let unique_names: HashSet<_> = kept_names.into_iter().collect();
    assert_eq!(unique_names.len(), ENTRIES_FILLING_SEVERAL_LISTING_BUFFERS);
}

#[test]
fn empty_folder_lists_nothing() {
    let sandbox = TempDir::new().unwrap();
    assert!(list(sandbox.path()).is_empty());
}

#[test]
fn listing_never_enters_a_link() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join("folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("file"), "").unwrap();
    let link = sandbox.path().join("link");
    link_to_folder(&folder, &link);
    assert_eq!(list_error(&link).kind(), io::ErrorKind::NotADirectory);
}

#[test]
fn link_with_a_trailing_separator_is_still_a_link() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join("folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("file"), "").unwrap();
    let link = sandbox.path().join("link");
    link_to_folder(&folder, &link);
    let expected = metadata(&link).unwrap();
    for path in [link.join(""), link.join(".")] {
        assert_eq!(metadata(&path).unwrap(), expected, "{}", path.display());
        assert_eq!(list_error(&path).kind(), io::ErrorKind::NotADirectory);
    }
}

#[test]
fn folder_with_a_trailing_separator_is_still_a_folder() {
    let sandbox = TempDir::new().unwrap();
    fs::write(sandbox.path().join("file"), "").unwrap();
    for path in [sandbox.path().join(""), sandbox.path().join(".")] {
        assert_eq!(metadata(&path).unwrap().kind, Kind::Dir);
        assert_eq!(list(&path).len(), 1);
    }
}

#[test]
fn missing_folder_is_an_error_and_not_an_empty_listing() {
    let sandbox = TempDir::new().unwrap();
    let missing = sandbox.path().join("missing");
    assert_eq!(list_error(&missing).kind(), io::ErrorKind::NotFound);
    assert_eq!(
        metadata(&missing).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn a_folder_that_i_made_can_hold_my_cache_and_a_missing_one_cannot() {
    let sandbox = TempDir::new().unwrap();
    assert!(can_hold_my_cache(sandbox.path()));
    assert!(!can_hold_my_cache(&sandbox.path().join("missing")));
}

#[cfg(windows)]
#[test]
fn a_folder_that_windows_makes_for_the_profiles_can_hold_my_cache() {
    let drive = std::env::var("SystemDrive").unwrap();
    assert!(can_hold_my_cache(Path::new(&format!("{drive}\\Users"))));
    let system = std::env::var("SystemRoot").unwrap();
    assert!(!can_hold_my_cache(Path::new(&system)));
}
