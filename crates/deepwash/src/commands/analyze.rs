use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use deepwash_core::model::CancelToken;
use deepwash_core::platform::Mounts;
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{
    Exploration, Explored, FolderEntry, FolderFacts, FolderId, Tree, Walker,
};

use super::rights::warn_about_a_root_login;
use super::walker::{load_mounts, start_walker};
use crate::cli::AnalyzeArgs;
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::describe_analysis_as_document;
use crate::out::text::describe_analysis;
use crate::run::tell_when_slow;
use crate::session::Session;

const AWAITED: &str = "Reading the folders, to know where the space goes.";

pub struct Analysis {
    pub folder: AnalysedFolder,
    pub explored: Explored,
    pub is_cancelled: bool,
    pub ended: SystemTime,
}

pub struct AnalysedFolder {
    pub path: PathBuf,
    pub facts: FolderFacts,
    pub problem: Option<String>,
    pub entries: Vec<AnalysedEntry>,
}

pub struct AnalysedEntry {
    pub entry: FolderEntry,
    pub inside: Option<AnalysedFolder>,
}

pub fn analyze(
    arguments: &AnalyzeArgs,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let session = Session::open()?;
    if let Some(warning) = warn_about_a_root_login() {
        console.warn(warning);
    }
    let (walker, exploration) = start_exploration(arguments.path.as_deref(), &session)?;
    let tree = exploration.share_tree();
    let analysis = tell_when_slow(console, AWAITED, || {
        let explored = walker.explore(exploration, cancel);
        let mounts = load_mounts()?;
        let reader = Reader {
            tree: &tree,
            mounts: &mounts,
            cancel,
        };
        Ok(Analysis {
            folder: reader.open(tree.root(), arguments.choose_depth()),
            explored,
            is_cancelled: cancel.is_cancelled(),
            ended: SystemTime::now(),
        })
    })?;
    console.detail(&format!("{} entries read", analysis.explored.entries));
    let exit = if analysis.is_cancelled {
        Exit::Cancelled
    } else {
        Exit::Success
    };
    if console.writes_json {
        let document = describe_analysis_as_document(&analysis);
        return Ok(console.deliver_document(&document, exit));
    }
    let text = describe_analysis(&analysis, console.painter);
    Ok(console.deliver(&text, exit))
}

pub fn start_exploration(
    folder: Option<&Path>,
    session: &Session,
) -> Result<(Arc<Walker>, Exploration), Failure> {
    let folder = folder.unwrap_or(&session.dirs.home);
    let exploration = Exploration::open(folder).map_err(|error| {
        let folder = clean_text(folder.as_os_str());
        Failure::usage(format!(
            "'{folder}' is not a folder that can be read: {error}. Give a folder that exists and that you may list"
        ))
    })?;
    let walker = start_walker(session.loaded.config.threads)?;
    Ok((walker, exploration))
}

struct Reader<'analysis> {
    tree: &'analysis Tree,
    mounts: &'analysis Mounts,
    cancel: &'analysis CancelToken,
}

impl Reader<'_> {
    fn open(&self, folder: FolderId, levels: u8) -> AnalysedFolder {
        let mut opened = self.tree.list_entries(folder, self.mounts).join(self.tree);
        opened.entries.sort_by(|one, other| {
            let by_size = one.compare_sizes(other);
            by_size.then_with(|| one.name.cmp(&other.name))
        });
        let open_entry = |entry: FolderEntry| AnalysedEntry {
            inside: entry
                .id
                .filter(|_| levels > 1 && entry.shown.is_some() && !self.cancel.is_cancelled())
                .map(|folder| self.open(folder, levels - 1)),
            entry,
        };
        AnalysedFolder {
            path: opened.path,
            facts: opened.facts,
            problem: opened.problem,
            entries: opened.entries.into_iter().map(open_entry).collect(),
        }
    }
}
