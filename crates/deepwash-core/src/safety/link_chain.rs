use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::iter;
use std::path::{Component, Path, PathBuf};

const LONGEST_CHAIN: usize = 64;

pub(super) fn list_spellings(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut spellings = vec![folder.to_path_buf()];
    let mut walk = LinkWalk::start(folder);
    while let Some(link) = walk.follow_next_link()? {
        if spellings.len() > LONGEST_CHAIN {
            return Err(io::Error::other("too many links lead to it"));
        }
        spellings.push(link.spelling);
    }
    spellings.push(walk.real_folder);
    Ok(spellings)
}

pub(super) fn list_links_to(path: &Path) -> Vec<PathBuf> {
    let mut walk = LinkWalk::start(path);
    iter::from_fn(|| walk.follow_next_link().ok().flatten())
        .take(LONGEST_CHAIN)
        .map(|link| link.path)
        .collect()
}

struct FollowedLink {
    path: PathBuf,
    spelling: PathBuf,
}

enum Step {
    Restart(PathBuf),
    GoUp,
    Enter(OsString),
}

struct LinkWalk {
    real_folder: PathBuf,
    remaining_steps: VecDeque<Step>,
}

impl LinkWalk {
    fn start(folder: &Path) -> Self {
        Self {
            real_folder: PathBuf::new(),
            remaining_steps: list_steps(folder).into(),
        }
    }

    fn follow_next_link(&mut self) -> io::Result<Option<FollowedLink>> {
        while let Some(step) = self.remaining_steps.pop_front() {
            let Step::Enter(name) = step else {
                take_step(&mut self.real_folder, &step);
                continue;
            };
            let entered = self.real_folder.join(&name);
            if !fs::symlink_metadata(&entered)?.is_symlink() {
                self.real_folder = entered;
                continue;
            }
            let spelling = self.spell_below(&entered);
            for step in list_steps(&fs::read_link(&entered)?).into_iter().rev() {
                self.remaining_steps.push_front(step);
            }
            return Ok(Some(FollowedLink {
                path: entered,
                spelling,
            }));
        }
        Ok(None)
    }

    fn spell_below(&self, link: &Path) -> PathBuf {
        let mut spelling = link.to_path_buf();
        for step in &self.remaining_steps {
            match step {
                Step::GoUp => spelling.push(Component::ParentDir),
                Step::Restart(_) | Step::Enter(_) => take_step(&mut spelling, step),
            }
        }
        spelling
    }
}

fn take_step(folder: &mut PathBuf, step: &Step) {
    match step {
        Step::Restart(root) => folder.push(root),
        Step::Enter(name) => folder.push(name),
        Step::GoUp => {
            folder.pop();
        }
    }
}

fn list_steps(path: &Path) -> Vec<Step> {
    path.components()
        .filter_map(|component| match component {
            Component::Prefix(_) | Component::RootDir => {
                Some(Step::Restart(component.as_os_str().into()))
            }
            Component::CurDir => None,
            Component::ParentDir => Some(Step::GoUp),
            Component::Normal(name) => Some(Step::Enter(name.to_os_string())),
        })
        .collect()
}
