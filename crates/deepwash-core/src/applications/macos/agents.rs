use std::io::Cursor;
use std::path::{Path, PathBuf};

use plist::Value;

use super::binary_list::{TopDictionary, is_binary};
use crate::applications::local_paths::{LocalPaths, NotLocal};

const ENDING: &str = "plist";
const LABEL: &str = "Label";
const PROGRAM: &str = "Program";
const PROGRAM_AND_ARGUMENTS: &str = "ProgramArguments";
const LARGEST_FILE: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Agent {
    pub file: String,
    pub label: String,
    pub program: PathBuf,
}

pub(crate) fn find_agents(
    local: &LocalPaths,
    folder: &Path,
    bundle: &Path,
) -> Result<Vec<Agent>, String> {
    let is_inside = |agent: &Agent| {
        let real = local.resolve(&agent.program);
        agent.program.is_absolute()
            && real.is_ok_and(|real| real != bundle && real.starts_with(bundle))
    };
    let agents = describe_all(local, folder)?.into_iter();
    Ok(agents.filter(is_inside).collect())
}

pub(crate) fn find_agents_without_their_program(
    local: &LocalPaths,
    folder: &Path,
) -> Result<Vec<Agent>, String> {
    let is_gone = |agent: &Agent| {
        let real = local.resolve(&agent.program);
        agent.program.is_absolute()
            && matches!(real, Err(NotLocal::Missing | NotLocal::LeadsNowhere(_)))
    };
    let agents = describe_all(local, folder)?.into_iter();
    Ok(agents.filter(is_gone).collect())
}

pub(crate) fn list_labels(local: &LocalPaths, folder: &Path) -> Result<Vec<String>, String> {
    let files = local.list_folder(folder);
    let files = files.map_err(|problem| format!("it {problem}"))?;
    let lists = files
        .iter()
        .filter(|file| file.extension().is_some_and(|ending| ending == ENDING));
    let labels = lists.map(|file| {
        let content = local.read_start(file, LARGEST_FILE).ok();
        let label = content.and_then(|content| read_texts(&content)?.0);
        label.ok_or_else(|| format!("'{}' cannot be read", file.display()))
    });
    labels.collect()
}

fn describe_all(local: &LocalPaths, folder: &Path) -> Result<Vec<Agent>, String> {
    let files = local.list_folder(folder);
    let files = files.map_err(|problem| format!("it {problem}"))?;
    let described = files.iter().filter_map(|file| {
        let name = file.file_name()?.to_str()?;
        file.extension().filter(|ending| *ending == ENDING)?;
        let content = local.read_start(file, LARGEST_FILE).ok()?;
        let (label, program) = read_agent(&content)?;
        Some(Agent {
            file: name.to_string(),
            label,
            program,
        })
    });
    Ok(described.collect())
}

pub(crate) fn read_agent(content: &[u8]) -> Option<(String, PathBuf)> {
    let (label, program) = read_texts(content)?;
    Some((label?, program?.into()))
}

fn read_texts(content: &[u8]) -> Option<(Option<String>, Option<String>)> {
    Some(if is_binary(content) {
        let list = TopDictionary::read(content)?;
        let program = list.find_text(PROGRAM);
        let program = program.or_else(|| list.find_first_text(PROGRAM_AND_ARGUMENTS));
        (list.find_text(LABEL), program)
    } else {
        let list = Value::from_reader_xml(Cursor::new(content)).ok()?;
        let list = list.as_dictionary()?;
        let read = |value: &Value| value.as_string().map(str::to_string);
        let first = || read(list.get(PROGRAM_AND_ARGUMENTS)?.as_array()?.first()?);
        let program = list.get(PROGRAM).and_then(read).or_else(first);
        (list.get(LABEL).and_then(read), program)
    })
}
