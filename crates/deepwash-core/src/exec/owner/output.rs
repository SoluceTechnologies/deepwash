use std::io::{self, Read, Seek, SeekFrom};
use std::process::Stdio;

use super::private_file::PrivateFile;

const LONGEST_END: u64 = 4_000;
const LARGEST_OUTPUT: u64 = 16_000_000;

pub(super) struct Output(Option<PrivateFile>);

impl Output {
    pub fn open() -> Self {
        Self::keep_in(PrivateFile::open())
    }

    pub fn keep_in(file: io::Result<PrivateFile>) -> Self {
        Self(file.ok())
    }

    pub fn share(&mut self) -> Stdio {
        let given = self.0.as_ref().and_then(|file| file.given.try_clone().ok());
        if given.is_none() {
            self.0 = None;
        }
        given.map_or_else(Stdio::null, Stdio::from)
    }

    pub fn forget_what_is_too_long(&self) {
        let Some(file) = &self.0 else {
            return;
        };
        let length = file.kept.metadata().map_or(0, |file| file.len());
        if length > LARGEST_OUTPUT {
            let _ = file.empty();
        }
    }

    pub fn read_the_end(&mut self) -> Option<String> {
        self.0.as_mut().and_then(|file| read_the_end(file).ok())
    }
}

fn read_the_end(file: &mut PrivateFile) -> io::Result<String> {
    let length = file.kept.metadata()?.len();
    let start = length.saturating_sub(LONGEST_END);
    file.kept.seek(SeekFrom::Start(start))?;
    let mut end = Vec::new();
    file.kept.by_ref().take(LONGEST_END).read_to_end(&mut end)?;
    Ok(String::from_utf8_lossy(&end).into_owned())
}
