use std::path::Path;

use deepwash_core::config::{Config, ThemeChoice, locate_config_file};

use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::{ConfigEntry, Document};
use crate::out::text::describe_config;
use crate::session::Session;

pub struct ConfigReport<'a> {
    pub file: &'a Path,
    pub file_exists: bool,
    pub history_folder: &'a Path,
    pub config: &'a Config,
}

impl ConfigReport<'_> {
    pub fn name_theme(&self) -> &'static str {
        match self.config.theme {
            ThemeChoice::Auto => "auto",
            ThemeChoice::Dark => "dark",
            ThemeChoice::Light => "light",
        }
    }
}

pub fn show_config(console: &mut Console) -> Result<Exit, Failure> {
    let session = Session::open()?;
    let file = locate_config_file(&session.dirs);
    let report = ConfigReport {
        file: &file,
        file_exists: file.symlink_metadata().is_ok(),
        history_folder: &session.dirs.state,
        config: &session.loaded.config,
    };
    for warning in &session.loaded.warnings {
        console.warn(warning);
    }
    let problem = session.loaded.broken.as_ref();
    let problem = problem
        .map(|error| Failure::refused(format!("{error}\nUntil then, nothing can be removed")));
    if let Some(problem) = &problem {
        console.report(problem);
    }
    let exit = problem
        .as_ref()
        .map_or(Exit::Success, |problem| problem.exit);
    if !console.writes_json {
        return Ok(console.deliver(&describe_config(&report), exit));
    }
    let mut document = Document::new(Some("config"), true);
    document.notes = session.loaded.warnings.clone();
    document.errors = problem.iter().map(Into::into).collect();
    document.config = Some(ConfigEntry::from(&report));
    Ok(console.deliver_document(&document, exit))
}
