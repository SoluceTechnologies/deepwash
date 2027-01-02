use super::OwnerTools;
use super::ask::Question;
use crate::applications::{Source, leave_out_architecture};
use crate::exec::probe::Program;
use crate::model::CancelToken;

const IS_GONE: [&str; 2] = ["not-installed", "config-files"];
const DEBIAN: (Program, &str, [&str; 2]) = (
    Program::DpkgQuery,
    "dpkg-query",
    [
        "--show",
        r"--showformat=${db:Status-Status}\t${binary:Package}\n",
    ],
);

impl OwnerTools {
    pub(super) fn list_installed_packages(
        &self,
        source: Source,
        cancel: &CancelToken,
    ) -> Result<Vec<String>, String> {
        let Source::Apt = source else {
            return Err("nobody can be asked what is still installed".into());
        };
        let (name, program, arguments) = DEBIAN;
        let file = self.system_programs.find(program);
        let file = file.ok_or_else(|| format!("{program} was not found"))?;
        let question = Question {
            name,
            file: &file,
            arguments: arguments.map(str::to_string).to_vec(),
            variables: &[],
            code_of_an_answer: None,
            search_path: self.system_programs.write_search_path(),
        };
        let answer = self
            .ask(question, cancel)
            .map_err(|error| error.to_string())?;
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
