use std::fs;
use std::io::{self, Write};
use std::path::Path;

use deepwash_core::config::{add_keep, locate_config_file};
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;

use super::fixtures::{
    Streams, create_project, find_made_up_home, find_made_up_home_for_engines, talk, talk_through,
};
use super::two_engines::TwoEngines;
use crate::exit::Exit;

fn keep(folder: &Path) {
    add_keep(&Dirs::from_env().unwrap(), folder).unwrap();
}

pub fn write_settings(text: &str) {
    let file = locate_config_file(&Dirs::from_env().unwrap());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

struct ActsOnce<'a> {
    text: Vec<u8>,
    act: &'a (dyn Fn() + Sync),
}

impl Write for ActsOnce<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.text.is_empty() {
            (self.act)();
        }
        self.text.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_folder_kept_while_the_question_waits_stays() {
    let name = "commands::tests::late_settings::a_folder_kept_while_the_question_waits_stays";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let target = create_project(&home);
    let conversation = talk(&["--apply"], &CancelToken::new(), &|| {
        keep(&target);
        Ok("y".into())
    });
    assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
    assert!(conversation.results.contains("keep list"));
    assert!(target.join("app").exists());
}

#[test]
fn a_folder_kept_after_the_scan_stays_without_a_question_too() {
    let name =
        "commands::tests::late_settings::a_folder_kept_after_the_scan_stays_without_a_question_too";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let target = create_project(&home);
    let act = || keep(&target);
    let mut results = ActsOnce {
        text: Vec::new(),
        act: &act,
    };
    let streams = Streams {
        results: &mut results,
        messages: &mut Vec::new(),
        are_results_on_screen: true,
    };
    let never = || -> io::Result<String> { panic!("nothing is asked") };
    let exit = talk_through(streams, &["--apply", "--yes"], &CancelToken::new(), &never);
    let text = String::from_utf8(results.text).unwrap();
    assert_eq!(exit, Exit::Refused, "{text}");
    assert!(target.join("app").exists());
}

#[test]
fn settings_that_became_unusable_while_the_question_waits_stop_the_removal() {
    let name = "commands::tests::late_settings::settings_that_became_unusable_while_the_question_waits_stop_the_removal";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let target = create_project(&home);
    for text in ["keep = [", "kept = [\"~/Projects\"]"] {
        write_settings("");
        let conversation = talk(&["--apply"], &CancelToken::new(), &|| {
            write_settings(text);
            Ok("y".into())
        });
        assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
        assert!(target.join("app").exists());
    }
}

#[test]
fn an_engine_loses_nothing_when_the_settings_became_unusable() {
    let name =
        "commands::tests::late_settings::an_engine_loses_nothing_when_the_settings_became_unusable";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let conversation = engines.talk_with(
        &["--apply"],
        Some(&|| {
            write_settings("keep = [");
            Ok("y".into())
        }),
    );
    assert_eq!(conversation.unwrap().exit, Exit::Refused);
    assert_eq!(engines.count_changes(), [0, 0]);
}

#[test]
fn a_longer_age_written_while_the_question_waits_counts() {
    let name =
        "commands::tests::late_settings::a_longer_age_written_while_the_question_waits_counts";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let target = create_project(&home);
    let conversation = talk(&["--apply"], &CancelToken::new(), &|| {
        write_settings("recent_days = 60");
        Ok("y".into())
    });
    assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
    assert!(conversation.results.contains("changed in the last 60 days"));
    assert!(target.join("app").exists());
}
