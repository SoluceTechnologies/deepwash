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
