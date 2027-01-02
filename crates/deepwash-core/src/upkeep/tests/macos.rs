use super::computer::{TestComputer, assert_needed, assert_not_needed, assert_unknown};
use crate::exec::DAMAGED_PROPERTY_LISTS;
use crate::upkeep::checks::macos::{launch_agents, preferences};

const PREFERENCES: &str = "home/lena/Library/Preferences";

fn add_agent(computer: &TestComputer, place: &str, program: &str) {
    let program = computer.fill(program);
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
         <key>Label</key><string>example.acme</string>\
         <key>ProgramArguments</key><array><string>{program}</string></array></dict></plist>"
    );
    computer.write(place, content);
}

#[test]
fn an_agent_without_its_program_is_named() {
    let computer = TestComputer::new();
    computer.write("Applications/Acme.app/Contents/MacOS/Acme", "");
    add_agent(
        &computer,
        "Library/LaunchAgents/good.plist",
        "{root}/Applications/Acme.app/Contents/MacOS/Acme",
    );
    assert_not_needed(&computer.check(launch_agents::check));
    for folder in ["home/lena/Library/LaunchAgents", "Library/LaunchDaemons"] {
        let place = format!("{folder}/old.plist");
        add_agent(&computer, &place, "{root}/Library/Acme/old");
    }
    let names = [
        "{root}/home/lena/Library/LaunchAgents/old.plist: {root}/Library/Acme/old",
        "{root}/Library/LaunchDaemons/old.plist: {root}/Library/Acme/old",
    ]
    .map(|name| computer.fill(name));
    let names = names.each_ref().map(String::as_str);
    assert_needed(&computer.check(launch_agents::check), &names);
}

#[test]
fn an_agent_on_another_disk_or_without_a_program_is_not_judged() {
    let computer = TestComputer::new();
    add_agent(
        &computer,
        "Library/LaunchAgents/a.plist",
        "{root}/Volumes/Backup/acme",
    );
    assert_unknown(&computer.check(launch_agents::check));
    let computer = TestComputer::new();
    computer.write("Library/LaunchAgents/a.plist", "no list");
    assert_unknown(&computer.check(launch_agents::check));
}

#[test]
fn an_agent_named_without_a_folder_is_counted_and_is_no_doubt() {
    let computer = TestComputer::new();
    add_agent(&computer, "Library/LaunchAgents/a.plist", "acme-nowhere");
    let answer = computer.check(launch_agents::check);
    assert_not_needed(&answer);
    assert!(answer.details[0].starts_with("1 entry was left out"));
}

#[test]
fn only_files_that_plutil_refuses_are_named() {
    let mut computer = TestComputer::new();
    for name in ["good.plist", "bad.plist", "notes.txt"] {
        computer.write(&format!("{PREFERENCES}/{name}"), "{}");
    }
    let folder = computer.root.join(PREFERENCES);
    let shown = folder.to_str().unwrap().to_string();
    let answer = format!("{shown}/good.plist: OK\n{shown}/bad.plist: Unexpected character\n");
    computer.answer_with(&DAMAGED_PROPERTY_LISTS, move |files| {
        assert_eq!(files.len(), 2);
        Ok(answer.clone().into_bytes())
    });
    let bad = format!("{shown}/bad.plist");
    assert_needed(&computer.check(preferences::check), &[&bad]);
}

#[test]
fn an_answer_of_plutil_that_calls_nothing_good_is_not_trusted() {
    let mut computer = TestComputer::new();
    computer.write(&format!("{PREFERENCES}/a.plist"), "{}");
    let answer = format!("{{root}}/{PREFERENCES}/a.plist: cannot start\n");
    computer.answer(&DAMAGED_PROPERTY_LISTS, &answer);
    assert_unknown(&computer.check(preferences::check));
}

#[test]
fn a_file_that_plutil_does_not_mention_is_a_doubt() {
    let mut computer = TestComputer::new();
    for name in ["a.plist", "b.plist", "c\nd.plist"] {
        computer.write(&format!("{PREFERENCES}/{name}"), "{}");
    }
    let answer = format!("{{root}}/{PREFERENCES}/a.plist: OK\n");
    computer.answer(&DAMAGED_PROPERTY_LISTS, &answer);
    let answer = computer.check(preferences::check);
    assert_unknown(&answer);
    assert_eq!(answer.details.len(), 2);
}
