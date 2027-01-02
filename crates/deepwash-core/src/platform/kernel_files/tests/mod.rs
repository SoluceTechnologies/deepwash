mod battery;
mod btrfs;
mod counters;
mod graphics;
mod rest;
mod sensors;

use std::fs;
use std::path::Path;

fn write_files(folder: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}
