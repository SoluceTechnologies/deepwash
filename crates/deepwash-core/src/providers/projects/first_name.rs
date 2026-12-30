use std::ffi::OsString;
use std::sync::Mutex;

use crate::scan::locking::lock;

#[derive(Default)]
pub struct FirstName(Mutex<Option<OsString>>);

impl FirstName {
    pub fn keep_if_first(&self, name: OsString) {
        let mut first = lock(&self.0);
        if first.as_ref().is_none_or(|first| name < *first) {
            *first = Some(name);
        }
    }

    pub fn take(&self) -> Option<OsString> {
        lock(&self.0).take()
    }
}
