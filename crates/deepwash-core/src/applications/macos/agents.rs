use std::io::Cursor;
use std::path::{Path, PathBuf};

use plist::Value;

use super::binary_list::{TopDictionary, is_binary};
use crate::applications::local_paths::LocalPaths;
use crate::platform::Mounts;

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
    mounts: &Mounts,
    folder: &Path,
    bundle: &Path,
) -> Result<Vec<Agent>, String> {
    let local = LocalPaths::new(mounts.clone());
    let files = local.list_folder(folder);
    let files = files.map_err(|problem| format!("it {problem}"))?;
    let agents = files.iter().filter_map(|file| {
        let content = local.read_start(file, LARGEST_FILE);
        let (label, program) = read_agent(&content.ok()?)?;
        let is_inside = program.is_absolute()
            && local
                .resolve(&program)
                .is_ok_and(|real| real != bundle && real.starts_with(bundle));
        let name = file.file_name()?.to_str()?;
        let is_a_list = file.extension().is_some_and(|ending| ending == ENDING);
        (is_inside && is_a_list).then(|| Agent {
            file: name.to_string(),
            label,
            program,
        })
    });
    Ok(agents.collect())
}

fn read_agent(content: &[u8]) -> Option<(String, PathBuf)> {
    let (label, program) = if is_binary(content) {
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
    };
    Some((label?, program?.into()))
}
