use super::OwnerTools;
use super::ask::Question;
use crate::applications::{Source, leave_out_architecture};
use crate::exec::probe::Program;
use crate::model::CancelToken;

const IS_GONE: [&str; 2] = ["not-installed", "config-files"];
const DEBIAN: Listing = Listing {
    name: Program::DpkgQuery,
    program: "dpkg-query",
    arguments: &[
        "--show",
        r"--showformat=${db:Status-Status}\t${binary:Package}\n",
    ],
};
const RPM: Listing = Listing {
    name: Program::Rpm,
    program: "rpm",
    arguments: &[
        "--query",
        "--all",
        "--queryformat",
        r"installed\t%{NAME}.%{ARCH}\n",
    ],
};

const PACMAN: Listing = Listing {
    name: Program::Pacman,
    program: "pacman",
    arguments: &["--query"],
};

struct Listing {
    name: Program,
    program: &'static str,
    arguments: &'static [&'static str],
}

impl OwnerTools {
    pub(super) fn list_installed_packages(
        &self,
        source: Source,
        cancel: &CancelToken,
    ) -> Result<Vec<String>, String> {
        let listing = match source {
            Source::Apt => DEBIAN,
            Source::Dnf | Source::Zypper => RPM,
            Source::Pacman => PACMAN,
            _ => return Ok(Vec::new()),
        };
        let file = self.system_programs.find(listing.program);
        let file = file.ok_or_else(|| format!("{} was not found", listing.program))?;
        let environment = self.choose_environment_of_a_listing();
        let environment = environment.map_err(|error| error.to_string())?;
        let question = Question {
            name: listing.name,
            file: &file,
            arguments: listing.arguments.iter().map(ToString::to_string).collect(),
            answers_by_failing: false,
            environment: &environment,
        };
        let answer = self.ask(question, cancel);
        let answer = answer.map_err(|error| error.to_string())?;
        let answer = String::from_utf8_lossy(&answer);
        let installed = match source {
            Source::Pacman => read_names(&answer),
            _ => read_installed(&answer),
        };
        if installed.is_empty() {
            return Err(format!("{} named no package", listing.program));
        }
        Ok(installed)
    }
}

fn read_names(answer: &str) -> Vec<String> {
    let names = answer.lines().filter_map(|line| line.split(' ').next());
    names.map(str::to_string).collect()
}

pub(super) fn read_installed(answer: &str) -> Vec<String> {
    let rows = answer.lines().filter_map(|line| line.split_once('\t'));
    let installed = rows.filter(|(status, _)| !IS_GONE.contains(status));
    installed.map(|(_, name)| name.to_string()).collect()
}

pub(super) fn is_among(installed: &[String], source: Source, name: &str) -> bool {
    installed
        .iter()
        .any(|one| one == name || leave_out_architecture(source, one) == name)
}
