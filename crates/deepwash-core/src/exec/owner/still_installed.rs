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
            _ => return Err("nobody can be asked what is still installed".into()),
        };
        let file = self.system_programs.find(listing.program);
        let file = file.ok_or_else(|| format!("{} was not found", listing.program))?;
        let question = Question {
            name: listing.name,
            file: &file,
            arguments: listing.arguments.iter().map(ToString::to_string).collect(),
            variables: &[],
            answers_by_failing: false,
            search_path: self.system_programs.write_search_path(),
        };
        let answer = self.ask(question, cancel);
        let answer = answer.map_err(|error| error.to_string())?;
        Ok(read_installed(&String::from_utf8_lossy(&answer)))
    }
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
