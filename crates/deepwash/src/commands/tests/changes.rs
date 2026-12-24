use std::fs;

use deepwash_core::model::CancelToken;

use super::fixtures::{create_old_file, create_project, find_made_up_home, talk};
use crate::exit::Exit;

#[test]
fn a_folder_replaced_before_the_answer_stays() {
    let Some(home) =
        find_made_up_home("commands::tests::changes::a_folder_replaced_before_the_answer_stays")
    else {
        return;
    };
    let target = create_project(&home);
    let conversation = talk(&["--apply"], &CancelToken::new(), &|| {
        fs::rename(&target, target.with_file_name("moved")).unwrap();
        create_old_file(&target.join("precious"));
        Ok("y".into())
    });
    assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
    assert!(conversation.results.contains("skipped"));
    assert!(target.join("precious").exists());
}

#[test]
fn a_folder_used_before_the_answer_stays() {
    let Some(home) =
        find_made_up_home("commands::tests::changes::a_folder_used_before_the_answer_stays")
    else {
        return;
    };
    let target = create_project(&home);
    let conversation = talk(&["--apply"], &CancelToken::new(), &|| {
        fs::write(target.join("built-just-now"), "").unwrap();
        Ok("y".into())
    });
    assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
    assert!(conversation.results.contains("changed in the last 7 days"));
    assert!(target.join("app").exists());
}

#[test]
fn a_run_cancelled_before_or_after_the_list_removes_nothing() {
    let Some(home) = find_made_up_home(
        "commands::tests::changes::a_run_cancelled_before_or_after_the_list_removes_nothing",
    ) else {
        return;
    };
    let target = create_project(&home);
    let cancel = CancelToken::new();
    let later = talk(&["--apply"], &cancel, &|| {
        cancel.cancel();
        Ok("y".into())
    });
    assert_eq!(later.exit, Exit::Cancelled);
    assert!(later.results.contains("Cancelled"), "{}", later.results);
    let sooner = talk(&["--apply", "--json"], &cancel, &|| Ok("y".into()));
    assert_eq!(sooner.exit, Exit::Cancelled);
    let document: serde_json::Value = serde_json::from_str(&sooner.results).unwrap();
    assert_eq!(document["cancelled"], true);
    assert!(target.join("app").exists());
}

#[test]
fn a_filter_holds_until_the_removal_for_an_item_ticked_by_hand_too() {
    let Some(home) = find_made_up_home(
        "commands::tests::changes::a_filter_holds_until_the_removal_for_an_item_ticked_by_hand_too",
    ) else {
        return;
    };
    let config = home.join(if cfg!(target_os = "macos") {
        ".config"
    } else {
        "own"
    });
    let config = config.join("deepwash");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.toml"), "recent_days = 0").unwrap();
    let target = create_project(&home);
    let write_and_accept = || {
        fs::write(target.join("written-meanwhile"), "").unwrap();
        Ok("y".into())
    };
    let filtered = ["--apply", "--older-than", "20"];
    let conversation = talk(&filtered, &CancelToken::new(), &write_and_accept);
    assert_eq!(conversation.exit, Exit::Refused, "{}", conversation.results);
    assert!(conversation.results.contains("no longer passes"));
    assert!(target.join("app").exists());
}

#[test]
fn the_document_explains_each_chosen_item_that_was_refused() {
    let Some(home) = find_made_up_home(
        "commands::tests::changes::the_document_explains_each_chosen_item_that_was_refused",
    ) else {
        return;
    };
    let target = create_project(&home);
    let conversation = talk(&["--apply", "--json"], &CancelToken::new(), &|| {
        fs::write(target.join("built-just-now"), "").unwrap();
        Ok("y".into())
    });
    assert_eq!(conversation.exit, Exit::Refused);
    let document: serde_json::Value = serde_json::from_str(&conversation.results).unwrap();
    let error = &document["errors"][0];
    assert_eq!(error["id"], document["items"][0]["id"]);
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("changed in the last 7 days"), "{message}");
}
