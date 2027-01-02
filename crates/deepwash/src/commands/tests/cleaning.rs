use std::fs;
use std::io;

use deepwash_core::config::add_keep;
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;

use super::fixtures::{create_cache, find_made_up_home, talk_to_clean};
use super::late_settings::write_settings;
use crate::exit::Exit;

#[test]
fn a_cache_goes_only_after_a_clear_yes() {
    let name = "commands::tests::cleaning::a_cache_goes_only_after_a_clear_yes";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let cache = create_cache(&home);
    for (answer, stays) in [("\n", true), ("n\n", true), ("y\n", false)] {
        let read_answer = || -> io::Result<String> { Ok(answer.into()) };
        let conversation = talk_to_clean(&["--apply"], &CancelToken::new(), &read_answer);
        assert_eq!(conversation.exit, Exit::Success, "{}", conversation.results);
        assert!(conversation.messages.contains("[y/N]"));
        assert_eq!(cache.exists(), stays, "{answer:?}");
    }
}

#[test]
fn a_cache_kept_while_the_question_waits_stays() {
    let name = "commands::tests::cleaning::a_cache_kept_while_the_question_waits_stays";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let cache = create_cache(&home);
    let conversation = talk_to_clean(&["--apply"], &CancelToken::new(), &|| {
        add_keep(&Dirs::from_env().unwrap(), &cache).unwrap();
        Ok("y".into())
    });
    assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
    assert!(conversation.results.contains("keep list"));
    assert!(cache.join("entry").exists());
}

#[test]
fn settings_that_became_unusable_while_the_question_waits_stop_clean() {
    let name = "commands::tests::cleaning::settings_that_became_unusable_while_the_question_waits_stop_clean";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let cache = create_cache(&home);
    for text in ["keep = [", "kept = [\"~/.cache\"]"] {
        write_settings("");
        let conversation = talk_to_clean(&["--apply"], &CancelToken::new(), &|| {
            write_settings(text);
            Ok("y".into())
        });
        assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
        assert!(cache.join("entry").exists());
    }
}

#[test]
fn a_cache_used_while_the_question_waits_stays_when_an_age_was_asked_for() {
    let name = "commands::tests::cleaning::a_cache_used_while_the_question_waits_stays_when_an_age_was_asked_for";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    let cache = create_cache(&home);
    let asked = ["--apply", "--older-than", "20"];
    let conversation = talk_to_clean(&asked, &CancelToken::new(), &|| {
        fs::write(cache.join("written-meanwhile"), "").unwrap();
        Ok("y".into())
    });
    assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
    assert!(conversation.results.contains("no longer passes"));
    assert!(cache.join("entry").exists());
}
