use std::fs;
use std::path::Path;

use rustix::fs::{CWD, FileType, Mode, mknodat};

pub fn replace_by_a_pipe(path: &Path) {
    if path.exists() {
        fs::remove_file(path).unwrap();
    }
    let mine = Mode::RUSR | Mode::WUSR;
    mknodat(CWD, path, FileType::Fifo, mine, 0).unwrap();
}
