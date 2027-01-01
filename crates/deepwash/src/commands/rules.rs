use deepwash_core::rules::{Rule, RuleBook};
use deepwash_core::safety::System;
use deepwash_core::sanitize::clean_text;

use super::nearest::find_nearest;
use crate::cli::RulesAction;
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::{Document, RuleEntry};
use crate::out::text::{count_rules, describe_rules, explain_rule};

const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];

pub struct RulesReport {
    pub system: System,
    pub rules: Vec<&'static Rule>,
    pub counts_elsewhere: Vec<(System, usize)>,
}

pub fn load_rules() -> Result<&'static RuleBook, Failure> {
    RuleBook::load().map_err(|error| {
        Failure::new(
            Exit::SomeFailed,
            format!("the cleanup rules of Deepwash cannot be used, which is a defect: {error}"),
        )
    })
}

pub fn show_rules(action: Option<&RulesAction>, console: &mut Console) -> Result<Exit, Failure> {
    let book = load_rules()?;
    match action {
        None | Some(RulesAction::List) => {
            let report = RulesReport::read(book, System::CURRENT);
            if !console.writes_json {
                return Ok(
                    console.deliver(&describe_rules(&report, console.painter), Exit::Success)
                );
            }
            let entries = report.rules.iter().map(|rule| RuleEntry::from(*rule));
            let mut document = Document::new(Some("rules"));
            document.rules = Some(entries.collect());
            document.notes.push(count_rules(&report));
            Ok(console.deliver_document(&document, Exit::Success))
        }
        Some(RulesAction::Explain { id }) => {
            let rule = book.find(id).ok_or_else(|| explain_unknown(book, id))?;
            if !console.writes_json {
                return Ok(console.deliver(
                    &explain_rule(rule, System::CURRENT, console.painter),
                    Exit::Success,
                ));
            }
            let mut document = Document::new(Some("rules"));
            document.rules = Some(vec![rule.into()]);
            Ok(console.deliver_document(&document, Exit::Success))
        }
    }
}

impl RulesReport {
    fn read(book: &'static RuleBook, system: System) -> Self {
        let mut rules: Vec<&Rule> = book.iterate_for(system).collect();
        rules.sort_by_key(|rule| (rule.family, &rule.id));
        let others = SYSTEMS.into_iter().filter(|other| *other != system);
        Self {
            system,
            rules,
            counts_elsewhere: others
                .map(|other| (other, book.iterate_for(other).count()))
                .collect(),
        }
    }
}

fn explain_unknown(book: &RuleBook, id: &str) -> Failure {
    let nearest = find_nearest(id, book.iterate().map(|rule| rule.id.as_str()));
    let nearest = if nearest.is_empty() {
        String::new()
    } else {
        format!(" The nearest names are: {}.", nearest.join(", "))
    };
    let id = clean_text(id.as_ref());
    Failure::usage(format!(
        "no rule is named '{id}'.{nearest} 'deepwash rules' lists the rules of this system"
    ))
}
