mod commands;
mod fake_home;
mod overlap;
mod places;
mod places_checked_by_hand;
mod planting;
mod programs_of_each_rule;
mod protected;
mod risks;
mod rules_without_a_program;
mod running;
mod siblings;
mod speed;
mod unknown_places;

use crate::providers::caches::tests::fixtures::{read_book, write_rule};
use crate::rules::RuleBook;
use crate::safety::System;

const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];

fn load_book() -> &'static RuleBook {
    RuleBook::load().unwrap_or_else(|error| panic!("{error}"))
}

fn read_wrong_rule(lines: &str) -> &'static RuleBook {
    read_book(&[write_rule("wrong", lines)])
}

fn write_for_every_system(path: &str) -> String {
    format!("paths.linux = ['{path}']\npaths.macos = ['{path}']\npaths.windows = ['{path}']")
}
