use std::slice;

use super::planting::plant_book;
use super::{load_book, read_wrong_rule, write_for_every_system};
use crate::model::CancelToken;
use crate::platform::MadeUpProgram;
use crate::providers::caches::objection::Objection;
use crate::providers::caches::offer::Reached;
use crate::providers::caches::survey::Survey;
use crate::providers::caches::tests::fixtures::Workshop;
use crate::rules::RuleBook;
use crate::safety::System;

const RULES_WITHOUT_A_PROGRAM: [(&str, &str); 25] = [
    (
        "yarn-cache",
        "Yarn runs as node, and it downloads a package that is missing. The rule is not ticked",
    ),
    (
        "yarn-berry-cache",
        "Yarn runs as node, and it downloads a package that is missing. The rule is not ticked",
    ),
    (
        "corepack-cache",
        "Corepack runs as node, and it downloads a version that is missing",
    ),
    (
        "node-gyp-cache",
        "node-gyp runs as node, and a build that loses the headers fails and passes the next time",
    ),
    (
        "nvm-cache",
        "nvm is a function of the shell, and an installation that loses its archive is started again",
    ),
    (
        "electron-downloads",
        "the installation runs as node, and it downloads an archive that is missing",
    ),
    (
        "prisma-engines",
        "Prisma runs as node, from the copy of the engine in the project",
    ),
    (
        "playwright-browsers",
        "any program of a project may start these browsers, and they run from the cache itself, so \
         a running one is found there",
    ),
    (
        "puppeteer-browsers",
        "any script may start these browsers, and they run from the cache itself, so a running one \
         is found there",
    ),
    (
        "cypress-browsers",
        "Cypress runs from the cache itself, so a running one is found there",
    ),
    (
        "gradle-cache",
        "Gradle runs as java, as many other programs do. Its caution says to stop it first",
    ),
    (
        "maven-repository",
        "Maven runs as java, as many other programs do. The rule is data and never ticked",
    ),
    (
        "coursier-cache",
        "sbt and the build servers run as java. Its caution says to close them first",
    ),
    (
        "android-build-cache",
        "no version of the Android plugin since 2020 uses it, and the older ones run as java",
    ),
    (
        "android-studio-logs",
        "a running Android Studio changes its log every day, so that one is not ticked",
    ),
    (
        "cocoapods-cache",
        "CocoaPods runs as ruby, and it downloads a pod that is missing",
    ),
    (
        "expo-cache",
        "Expo runs as node, and it downloads what is missing",
    ),
    (
        "pyenv-cache",
        "pyenv is a script of the shell, and an installation that loses its archive is started again",
    ),
    (
        "journal-vacuum",
        "the service of the journal always runs, and the command leaves its active files",
    ),
    (
        "snap-old-revisions",
        "a program named snap runs in every session of a desktop, and the service does one change \
         at a time",
    ),
    (
        "nix-garbage",
        "programs run from the store itself, and the command keeps what a root reaches",
    ),
    (
        "rpm-ostree-clean",
        "the service has the name of the program and stays for a while, and the command asks it",
    ),
    (
        "component-store",
        "its page names no program that must be closed",
    ),
    ("trash", "the Trash belongs to no program"),
    (
        "recycle-bin",
        "Windows empties its Recycle Bin itself, whatever runs",
    ),
];

pub fn find_rules_that_ignore_their_program(book: &'static RuleBook) -> Vec<String> {
    let mut workshop = Workshop::with_book(book, System::CURRENT);
    plant_book(&workshop.home, book);
    let mut found = Vec::new();
    let with_places = book.iterate_for(System::CURRENT);
    for rule in with_places.filter(|rule| !rule.places.is_empty()) {
        let Some(program) = rule.skip_if_running.first() else {
            continue;
        };
        workshop.programs = vec![MadeUpProgram::named(program)];
        let (count, offered) = workshop.with_surroundings(|surroundings| {
            let cancel = CancelToken::new();
            let survey = Survey::new(&workshop.dirs(), surroundings, &cancel);
            let offers = survey.search(rule).reached;
            let is_offered = |place: &&Reached| {
                let is_running = matches!(place.objection, Some(Objection::Running(_)));
                place.stays.is_none() && !is_running
            };
            let offered = offers.iter().filter(is_offered);
            (offers.len(), offered.count())
        });
        if count == 0 || offered > 0 {
            found.push(format!("{}: {offered} of {count} are offered", rule.id));
        }
    }
    found
}

pub fn list_rules_without_a_program(book: &RuleBook) -> Vec<&str> {
    let rules = book.iterate();
    let rules = rules.filter(|rule| rule.skip_if_running.is_empty());
    rules.map(|rule| rule.id.as_str()).collect()
}

#[test]
fn every_place_of_a_rule_is_skipped_while_its_program_runs() {
    let found = find_rules_that_ignore_their_program(load_book());
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_rule_without_a_program_says_why_here() {
    let explained = RULES_WITHOUT_A_PROGRAM.map(|(id, _)| id);
    assert_eq!(list_rules_without_a_program(load_book()), explained);
    let wrong = read_wrong_rule(&write_for_every_system("~/.cache/tool"));
    assert_eq!(
        list_rules_without_a_program(wrong),
        slice::from_ref(&"wrong")
    );
}
