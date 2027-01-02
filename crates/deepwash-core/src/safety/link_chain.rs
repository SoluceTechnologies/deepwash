use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::iter;
use std::path::{Component, Path, PathBuf};

const LONGEST_CHAIN: usize = 64;

type TargetReader<'a> = &'a dyn Fn(&Path) -> io::Result<Option<PathBuf>>;

pub(super) fn list_spellings(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut spellings = vec![folder.to_path_buf()];
    let mut walk = LinkWalk::start(folder, &read_target_on_disk);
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
    let mut walk = LinkWalk::start(path, &read_target_on_disk);
    iter::from_fn(|| walk.follow_next_link().ok().flatten())
        .take(LONGEST_CHAIN)
        .map(|link| link.path)
        .collect()
}

pub(super) struct FollowedWay {
    pub links: Vec<PathBuf>,
    pub real_place: PathBuf,
}

pub(super) fn follow_links(path: &Path, read_target: TargetReader) -> io::Result<FollowedWay> {
    let mut walk = LinkWalk::start(path, read_target);
    let mut links = Vec::new();
    while let Some(link) = walk.follow_next_link()? {
        if links.len() >= LONGEST_CHAIN {
            return Err(io::Error::other("too many links lead to it"));
        }
        links.push(link.path);
    }
    Ok(FollowedWay {
        links,
        real_place: walk.real_folder,
    })
}

pub(crate) fn walk_through_links(path: &Path, read_target: TargetReader) -> io::Result<()> {
    let mut walk = LinkWalk::start(path, read_target);
    for _ in 0..=LONGEST_CHAIN {
        if walk.follow_next_link()?.is_none() {
            return Ok(());
        }
    }
    Err(io::Error::other("too many links lead to it"))
}

pub(super) fn read_target_on_disk(path: &Path) -> io::Result<Option<PathBuf>> {
    #[cfg(test)]
    crate::platform::questions::note_question(path);
    if fs::symlink_metadata(path)?.is_symlink() {
        fs::read_link(path).map(Some)
    } else {
        Ok(None)
    }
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

struct LinkWalk<'a> {
    read_target: TargetReader<'a>,
    real_folder: PathBuf,
    remaining_steps: VecDeque<Step>,
}

impl<'a> LinkWalk<'a> {
    fn start(folder: &Path, read_target: TargetReader<'a>) -> Self {
        Self {
            read_target,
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
            let Some(target) = (self.read_target)(&entered)? else {
                self.real_folder = entered;
                continue;
            };
            let spelling = self.spell_below(&entered);
            for step in list_steps(&target).into_iter().rev() {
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
