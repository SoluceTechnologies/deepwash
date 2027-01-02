use std::path::Path;

use super::OwnerTools;
use super::answer::Going;
use super::ask::Question;
use super::environment::Environment;
use super::removal_answers::{Removed, describe_removed, read_nevra, read_package};
use super::removal_offer::NoRemoval;
use crate::applications::Source;
use crate::exec::probe::{ProbeError, Program};
use crate::model::CancelToken;

const RPM: &str = "rpm";
const MOST_ROUNDS: usize = 200;
const ONLY_TESTS: [&str; 3] = ["--erase", "--test", "--"];
const ASKS_FOR_VERSIONS: [&str; 4] = [
    "--query",
    "--queryformat",
    r"%{NAME}.%{ARCH}\t%|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE}\n",
    "--",
];
const TITLE: &str = "error: Failed dependencies:";
const NEEDED_BY: &str = " is needed by (installed) ";
const ANOTHER_FORM: &str = "its answer has another form than expected";

impl OwnerTools {
    pub(super) fn ask_rpm_what_goes(
        &self,
        wanted: &str,
        cancel: &CancelToken,
    ) -> Result<Going, NoRemoval> {
        let rpm = self.system_programs.find(RPM);
        let rpm = rpm.ok_or(NoRemoval::NoProgram(RPM))?;
        let fail = |problem: &str| NoRemoval::Unknown(format!("{RPM}: {problem}"));
        let environment = self.choose_environment_of_a_listing();
        let environment = environment.map_err(|error| fail(&error.to_string()))?;
        let rpm = (rpm.as_path(), &environment);
        let mut names = vec![wanted.to_string()];
        for _ in 0..MOST_ROUNDS {
            let Err(problem) = self.ask_rpm(rpm, &ONLY_TESTS, &names, false, cancel) else {
                let versions = self.ask_rpm(rpm, &ASKS_FOR_VERSIONS, &names, false, cancel);
                let versions = versions.map_err(|error| fail(&error.to_string()))?;
                let removed = read_versions(&versions, &names).ok_or_else(|| fail(ANOTHER_FORM))?;
                return describe_removed(Source::Zypper, wanted, removed).map_err(fail);
            };
            if !matches!(problem, ProbeError::Failed { .. }) {
                return Err(fail(&problem.to_string()));
            }
            let answer = self.ask_rpm(rpm, &ONLY_TESTS, &names, true, cancel);
            let answer = answer.map_err(|error| fail(&error.to_string()))?;
            let needing = read_what_needs_them(&answer);
            let needing = needing.ok_or_else(|| fail(&problem.to_string()))?;
            let count_before = names.len();
            for name in needing {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            if names.len() == count_before {
                return Err(fail(ANOTHER_FORM));
            }
        }
        Err(fail("too many packages need each other"))
    }

    fn ask_rpm(
        &self,
        (rpm, environment): (&Path, &Environment),
        question: &[&str],
        names: &[String],
        answers_by_failing: bool,
        cancel: &CancelToken,
    ) -> Result<String, ProbeError> {
        let question = question.iter().map(ToString::to_string);
        let asked = Question {
            name: Program::Rpm,
            file: rpm,
            arguments: question.chain(names.iter().cloned()).collect(),
            answers_by_failing,
            environment,
        };
        let answer = self.ask(asked, cancel)?;
        Ok(String::from_utf8_lossy(&answer).into_owned())
    }
}

pub(super) fn read_what_needs_them(answer: &str) -> Option<Vec<String>> {
    let mut lines = answer.lines().filter(|line| !line.trim().is_empty());
    if lines.next() != Some(TITLE) {
        return None;
    }
    let read = |line: &str| {
        let (_, package) = line.rsplit_once(NEEDED_BY)?;
        read_nevra(package.trim()).map(|package| package.name)
    };
    lines.map(read).collect()
}

fn read_versions(answer: &str, names: &[String]) -> Option<Vec<Removed>> {
    let read = |line: &str| {
        let (name, version) = line.split_once('\t')?;
        read_package(name, version)
    };
    let removed: Vec<Removed> = answer.lines().map(read).collect::<Option<_>>()?;
    let is_listed = |name: &String| removed.iter().any(|one| one.name == *name);
    (removed.len() == names.len() && names.iter().all(is_listed)).then_some(removed)
}
