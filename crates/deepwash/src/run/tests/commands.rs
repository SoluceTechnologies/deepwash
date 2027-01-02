use std::path::PathBuf;

use deepwash_core::model::{Item, OwnerCommand, Plan, Selection, Target, Tool};
use deepwash_core::providers::{ALSO_CHANGES, COMMAND, PATH, WHAT_GOES};

use super::fixtures::describe_item;
use crate::out::text::{Painter, describe_plan};
use crate::run::question::write_question;
use crate::run::{Agreement, Findings};

const LINE: &str = "/usr/bin/tool prune";

fn find_a_command(is_ticked: bool) -> Findings {
    let details = [
        (WHAT_GOES, "a.pkg.tar.zst, b.pkg.tar.zst"),
        (ALSO_CHANGES, "/home/zoe/.cache/tool"),
    ];
    let item = Item {
        id: "owner:pnpm-store-prune".into(),
        tool: Tool::Clean,
        label: LINE.into(),
        details: details
            .map(|(name, value)| (name.into(), value.into()))
            .into(),
        target: Target::Owner {
            command: OwnerCommand::PnpmStorePrune,
            command_line: LINE.split(' ').map(str::to_string).collect(),
            passed_on: Vec::new(),
            extra: Vec::new(),
            place: Some(PathBuf::from("/home/zoe/store")),
            also_changes: vec![PathBuf::from("/home/zoe/.cache/tool")],
            shown: None,
        },
        preselected: is_ticked,
        ..describe_item("command")
    };
    let plan = Plan {
        items: vec![item],
        ..Plan::default()
    };
    Findings {
        selection: Selection::preselected(&plan),
        plan,
        ..Findings::default()
    }
}

#[test]
fn the_list_says_below_a_command_what_goes_and_what_else_changes() {
    let text = describe_plan(&find_a_command(false), Painter::plain());
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let line = lines.iter().position(|line| line.ends_with(LINE)).unwrap();
    assert_eq!(
        lines[line + 1..line + 4],
        [
            "owner:pnpm-store-prune",
            "What goes: a.pkg.tar.zst, b.pkg.tar.zst",
            "May also change: /home/zoe/.cache/tool",
        ]
    );
}

#[test]
fn the_question_names_what_else_a_selected_command_changes() {
    let ask = |is_ticked| {
        let findings = find_a_command(is_ticked);
        write_question(&findings, &Agreement::YesOrNo, None, Painter::plain())
    };
    let question = ask(true);
    let expected = "Runs: /usr/bin/tool prune\nMay also change: /home/zoe/.cache/tool\n";
    assert!(question.starts_with(expected), "{question}");
    assert!(!ask(false).contains("Runs: "));
}

#[test]
fn every_fact_of_an_application_is_in_the_list_and_in_the_question() {
    let facts = [
        (
            WHAT_GOES,
            "draw 1.0, draw-data 1.0, draw-plugins 1.0, helper 2.0",
        ),
        ("Starts", LINE),
        ("May go too", "what a plugin adds"),
        ("What stays", "its settings in /etc"),
        ("Window", "its own uninstaller opens, and asks there"),
    ];
    let mut findings = find_a_command(true);
    let item = &mut findings.plan.items[0];
    item.tool = Tool::Uninstall;
    item.label = "Draw".into();
    item.details = facts
        .map(|(name, value)| (name.into(), value.into()))
        .into();
    let list = describe_plan(&findings, Painter::plain());
    let question = write_question(&findings, &Agreement::YesOrNo, None, Painter::plain());
    for (name, value) in facts {
        let fact = format!("{name}: {value}");
        assert!(list.contains(&fact), "{list}");
        assert!(question.contains(&fact), "{question}");
    }
    assert!(question.contains("Uninstall: Draw"), "{question}");
}

fn find_one_path(words: &[&str]) -> Findings {
    let path = "/Library/Caches/tool";
    let mut findings = find_a_command(true);
    let item = &mut findings.plan.items[0];
    item.label = path.into();
    item.details = vec![(PATH.into(), path.into())];
    if !words.is_empty() {
        item.details.push((COMMAND.into(), words.join(" ")));
    }
    let Target::Owner { command_line, .. } = &mut item.target else {
        panic!("{item:?}");
    };
    *command_line = words.iter().map(|word| (*word).to_string()).collect();
    findings.selection = Selection::preselected(&findings.plan);
    findings
}

#[test]
fn the_question_names_a_path_that_goes_as_the_administrator_and_what_runs_for_it() {
    let ask =
        |findings: &Findings| write_question(findings, &Agreement::YesOrNo, None, Painter::plain());
    let words = ["sudo", "-H", "/opt/deepwash", "elevated"];
    let question = ask(&find_one_path(&words));
    let expected = "Removes: /Library/Caches/tool\nRuns: sudo -H /opt/deepwash elevated\n";
    assert!(question.starts_with(expected), "{question}");
    let question = ask(&find_one_path(&[]));
    assert!(!question.contains("/Library/Caches/tool"), "{question}");
}
