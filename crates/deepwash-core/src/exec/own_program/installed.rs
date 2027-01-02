use std::env;
use std::path::PathBuf;

use super::InstallSource;
use super::install_source::{find_running_file, find_source};
use super::records::is_in_a_build_folder;
use crate::exec::ask;
use crate::model::CancelToken;
use crate::safety::System;

#[derive(Debug, PartialEq, Eq)]
pub struct InstalledProgram {
    pub file: Option<PathBuf>,
    pub source: Result<InstallSource, String>,
}

pub fn find_installed_program(cancel: &CancelToken) -> InstalledProgram {
    let running = env::current_exe();
    let file = match find_running_file(running.as_deref()) {
        Ok(file) => file,
        Err(why) => {
            return InstalledProgram {
                file: None,
                source: Err(why),
            };
        }
    };
    let source = if is_in_a_build_folder(&file) {
        Err("it was built here and never installed".into())
    } else {
        find_source(&file, System::CURRENT, &|question, files| {
            ask(question, files, cancel)
        })
    };
    InstalledProgram {
        file: Some(file),
        source,
    }
}
