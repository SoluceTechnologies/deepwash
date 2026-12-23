use std::fs;
use std::process::Command;

use tempfile::TempDir;

use super::{NAME_OFFSET, parse_entries, read_dir_meta};
use crate::platform::{Kind, metadata};

const NAME_LENGTH_OFFSET: usize = 60;

fn encode_entry(next_entry_offset: u32, name: &str) -> Vec<u8> {
    let encoded_name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut entry = vec![0; NAME_OFFSET];
    entry[..4].copy_from_slice(&next_entry_offset.to_le_bytes());
    entry[NAME_LENGTH_OFFSET..NAME_LENGTH_OFFSET + 4]
        .copy_from_slice(&(encoded_name.len() as u32).to_le_bytes());
    entry.extend(encoded_name);
    entry
}

#[test]
fn entries_are_read_up_to_the_end_of_the_buffer() {
    let mut buffer = encode_entry(96, "a");
    buffer.resize(96, 0);
    buffer.extend(encode_entry(0, "last"));
    let names: Vec<_> = parse_entries(&buffer)
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["a", "last"]);
}

#[test]
fn damaged_listing_is_refused() {
    let complete = encode_entry(0, "name");
    assert!(parse_entries(&[]).is_none());
    assert!(parse_entries(&complete[..NAME_OFFSET - 1]).is_none());
    assert!(parse_entries(&complete[..complete.len() - 1]).is_none());
    assert!(parse_entries(&encode_entry(4096, "name")).is_none());
}

#[test]
fn junction_is_a_link_and_is_never_listed() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join("folder");
    let junction = sandbox.path().join("junction");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("file"), "").unwrap();
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&junction, &folder])
        .status()
        .unwrap();
    assert!(status.success());

    for path in [junction.clone(), junction.join(""), junction.join(".")] {
        assert_eq!(metadata(&path).unwrap().kind, Kind::Symlink);
        assert!(read_dir_meta(&path, &mut |_| panic!("the junction was entered")).is_err());
    }
    let mut listed_kind = None;
    read_dir_meta(sandbox.path(), &mut |entry| {
        let entry = entry.unwrap();
        if entry.name == "junction" {
            listed_kind = Some(entry.meta.kind);
        }
    })
    .unwrap();
    assert_eq!(listed_kind, Some(Kind::Symlink));
}

#[test]
fn listing_leaves_owner_and_links_undetermined() {
    let sandbox = TempDir::new().unwrap();
    fs::write(sandbox.path().join("file"), "").unwrap();
    read_dir_meta(sandbox.path(), &mut |entry| {
        let entry = entry.unwrap();
        assert_eq!(entry.meta.owner_is_me, None);
        assert_eq!(entry.meta.links, None);
    })
    .unwrap();
}
