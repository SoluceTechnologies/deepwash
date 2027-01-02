use deepwash_core::model::Risk;
use deepwash_core::rules::{Rule, RuleBook};

use super::say_what_it_does_by_default;

fn find_rule(id: &str) -> Rule {
    RuleBook::load().unwrap().find(id).unwrap().clone()
}

#[test]
fn systems_that_differ_have_one_sentence_each() {
    let by_path = find_rule("npm-cache");
    let by_command = Rule {
        risk: Risk::Safe,
        caution: None,
        places: by_path.places,
        ..find_rule("apt-clean")
    };
    assert_eq!(
        say_what_it_does_by_default(&by_command),
        "Linux: Not selected by default: its command needs the rights of the administrator\n\
         macOS: Selected by default: the program makes it again by itself\n\
         Windows: Selected by default: the program makes it again by itself\n"
    );
}

#[test]
fn systems_that_agree_share_their_sentence() {
    let sentence = "Not selected by default: its command needs the rights of the administrator\n";
    assert_eq!(
        say_what_it_does_by_default(&find_rule("dnf-clean")),
        sentence
    );
    let text = say_what_it_does_by_default(&find_rule("npm-cache"));
    assert_eq!(text.lines().count(), 1, "{text}");
}

#[test]
fn a_rule_that_is_selected_tells_its_caution_too() {
    let text = say_what_it_does_by_default(&find_rule("go-module-cache"));
    let expected = "Selected by default: the program makes it again by itself, although ";
    assert!(text.starts_with(expected), "{text}");
    for named in ["GOPATH", "toolchains"] {
        assert!(text.contains(named), "{text}");
    }
}
