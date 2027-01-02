use std::fs::{self, File};

use super::fixtures::Downloads;
use super::samples::{debian, disk_image};
use crate::model::Filters;

#[test]
fn a_file_replaced_after_the_scan_stays() {
    let downloads = Downloads::new();
    let path = downloads.write("Downloads/a.dmg", &disk_image());
    let item = downloads.find_only();
    downloads.ask_guard(&item).unwrap();
    let new = downloads.write("new", &disk_image());
    fs::rename(new, &path).unwrap();
    downloads.refuse(&item, "changed since it was shown");
}

#[test]
fn a_file_whose_contents_changed_stays() {
    let downloads = Downloads::new();
    let path = downloads.write("Downloads/a.dmg", &disk_image());
    let item = downloads.find_only();
    let date = fs::metadata(&path).unwrap().modified().unwrap();
    let keep_date = || {
        let file = File::options().write(true).open(&path).unwrap();
        file.set_modified(date).unwrap();
    };
    let mut longer = vec![1; 10];
    longer.extend(disk_image());
    fs::write(&path, longer).unwrap();
    keep_date();
    downloads.refuse(&item, "changed since it was shown");
    fs::write(&path, vec![1; disk_image().len()]).unwrap();
    keep_date();
    downloads.refuse(&item, "no longer an old installer");
    fs::remove_file(&path).unwrap();
    downloads.refuse(&item, "no longer an old installer");
}

#[test]
fn a_folder_that_became_a_project_after_the_scan_keeps_its_installers() {
    for mark in ["Downloads/old/.git/HEAD", "Downloads/Cargo.toml"] {
        let downloads = Downloads::new();
        downloads.write("Downloads/old/a.deb", &debian());
        let item = downloads.find_only();
        downloads.ask_guard(&item).unwrap();
        downloads.write(mark, b"");
        downloads.refuse(&item, "no longer an old installer");
    }
}

#[test]
fn a_file_outside_the_download_folders_is_refused() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/a.dmg", &disk_image());
    let item = downloads.find_only();
    downloads.folders = vec![downloads.locate("Desktop")];
    downloads.refuse(&item, "no longer an old installer");
}

#[test]
fn what_the_filters_leave_out_stays() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/a.dmg", &disk_image());
    let item = downloads.find_only();
    for (min_size, older_than, is_kept) in [
        (None, Some(15), false),
        (Some(1 << 30), None, true),
        (None, Some(30), true),
    ] {
        downloads.filters = Filters {
            min_size,
            older_than,
        };
        assert_eq!(downloads.ask_guard(&item).is_err(), is_kept);
    }
}
