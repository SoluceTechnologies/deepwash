use std::io;

use crate::model::FileIdentity;

#[derive(Debug)]
pub enum Arrival {
    Same,
    Other,
    Missing,
    Unreadable(io::Error),
}

impl Arrival {
    pub fn compare(found: io::Result<FileIdentity>, wanted: FileIdentity) -> Self {
        match found {
            Ok(identity) if identity == wanted => Self::Same,
            Ok(_) => Self::Other,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::Missing,
            Err(error) => Self::Unreadable(error),
        }
    }
}
