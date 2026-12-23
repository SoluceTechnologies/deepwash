use std::cell::Cell;
use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::path::Path;

use crate::safety::link_names::LinkNames;
use crate::safety::system::System;

const LINKS: usize = 5_000;

fn check_every_link(system: System) -> usize {
    let listings = Cell::new(0);
    let list = |_: &Path| {
        listings.set(listings.get() + 1);
        let names = (0..LINKS).map(|number| format!("link{number}").into());
        Ok(names.collect::<HashSet<OsString>>())
    };
    let names = LinkNames::new(system);
    for number in 0..LINKS {
        let link = Path::new("/work/links").join(format!("link{number}"));
        assert!(names.is_listed(&link, &list).unwrap());
    }
    listings.get()
}

#[test]
fn a_folder_of_links_is_listed_once() {
    assert_eq!(check_every_link(System::MacOs), 1);
    assert_eq!(check_every_link(System::Windows), 1);
}

#[test]
fn links_are_not_listed_where_letter_case_matters() {
    assert_eq!(check_every_link(System::Linux), 0);
}

#[test]
fn a_link_created_after_the_listing_is_found() {
    let names = LinkNames::new(System::MacOs);
    let list_with = |listed: &'static str| move |_: &Path| Ok(HashSet::from([listed.into()]));
    let link = Path::new("/work/new");
    assert!(!names.is_listed(link, &list_with("old")).unwrap());
    assert!(names.is_listed(link, &list_with("new")).unwrap());
}

#[test]
fn a_link_spelled_in_another_way_is_not_listed() {
    let names = LinkNames::new(System::MacOs);
    let list = |_: &Path| Ok(HashSet::from(["Link".into()]));
    assert!(names.is_listed(Path::new("/work/Link"), &list).unwrap());
    assert!(!names.is_listed(Path::new("/work/LINK"), &list).unwrap());
}

#[test]
fn a_folder_that_cannot_be_listed_is_an_error() {
    let names = LinkNames::new(System::Windows);
    let list = |_: &Path| Err(io::Error::other("denied"));
    assert!(names.is_listed(Path::new("/work/link"), &list).is_err());
}
