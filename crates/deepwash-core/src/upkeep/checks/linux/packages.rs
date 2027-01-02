use crate::applications::{Source, find_row, is_package_name};
use crate::exec::{
    UNNEEDED_DEBIAN_PACKAGES, UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR,
    UNNEEDED_PACMAN_PACKAGES,
};
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::computer::Computer;

const NOT_UNDERSTOOD: &str = "The answer of apt-get is not one that Deepwash understands";
const NOTHING: &str = "Each installed package was chosen by somebody or is needed by another one";
const INSTALLED_FOR_ANOTHER_ONE: &str = "Installed as a dependency for another package";

pub(in crate::upkeep) fn check_apt(computer: &Computer) -> Answer {
    let question = if computer.is_administrator {
        &UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR
    } else {
        &UNNEEDED_DEBIAN_PACKAGES
    };
    let answer = match computer.ask(question) {
        Ok(answer) => answer,
        Err(problem) => return problem,
    };
    let Some(found) = read_simulated_removals(&answer) else {
        return Answer::unknown(NOT_UNDERSTOOD);
    };
    let search = Search {
        found,
        ..Search::default()
    };
    search.judge(describe, NOTHING)
}

fn read_simulated_removals(answer: &str) -> Option<Vec<String>> {
    let lines = answer.lines();
    let removals = lines.filter_map(|line| line.strip_prefix("Remv "));
    let names = removals.map(|line| {
        line.split(' ')
            .next()
            .filter(|name| is_package_name(Source::Apt, name))
    });
    let names: Option<Vec<String>> = names.map(|name| name.map(str::to_string)).collect();
    let names = names?;
    let mut totals = answer.lines();
    let expected = format!(" newly installed, {} to remove and ", names.len());
    totals.any(|line| line.contains(&expected)).then_some(names)
}

pub(in crate::upkeep) fn check_pacman(computer: &Computer) -> Answer {
    let answer = match computer.ask(&UNNEEDED_PACMAN_PACKAGES) {
        Ok(answer) => answer,
        Err(problem) => return problem,
    };
    let blocks = answer.split("\n\n").map(str::trim);
    let mut search = Search::default();
    for block in blocks.filter(|block| !block.is_empty()) {
        match read_unneeded_package(block) {
            Some(Some(name)) => search.found.push(name),
            Some(None) => {}
            None => search.doubts.push("an entry of pacman".into()),
        }
    }
    search.judge(describe, NOTHING)
}

fn read_unneeded_package(block: &str) -> Option<Option<String>> {
    let name = find_row(block, "Name").filter(|name| is_package_name(Source::Pacman, name))?;
    let is_needed = find_row(block, "Required By")? != "None";
    let is_optional = find_row(block, "Optional For")? != "None";
    let is_chosen = find_row(block, "Install Reason")? != INSTALLED_FOR_ANOTHER_ONE;
    let is_unneeded = !is_needed && !is_optional && !is_chosen;
    Some(is_unneeded.then(|| name.to_string()))
}

fn describe(count: usize) -> String {
    format!(
        "{} installed for another one, and nothing needs them now",
        count_things(count, "package was", "packages were")
    )
}
