use std::path::{Path, PathBuf};

use super::fixtures::Workshop;
use crate::exec::owner_fixtures::{AGREEING_SUDO, MadeUpSystem};
use crate::model::{Item, OwnerCommand, Tool};
use crate::safety::Guard;
use crate::safety::tests::fixtures::{AgreeingGuard, describe_command};

const ARCHIVES: &str = "var/cache/apt/archives";

pub struct GuardThatRefuses(pub &'static str);

impl Guard for GuardThatRefuses {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        if item.id.contains(self.0) {
            return Err("its program runs".into());
        }
        Ok(())
    }
}

pub struct Cleaning {
    pub workshop: Workshop,
    pub system: MadeUpSystem,
}

impl Cleaning {
    pub fn new() -> Self {
        let mut workshop = Workshop::new();
        let root = workshop.home.outer_folder().join("system");
        let system = MadeUpSystem::at(&root, &workshop.home.dirs.home);
        workshop.owner_tools = system.tools();
        workshop.guard_tool_with(Tool::Clean, AgreeingGuard);
        system.add_system_program("sudo", AGREEING_SUDO);
        Self { workshop, system }
    }

    pub fn with_uv_and_apt() -> Self {
        let mut cleaning = Self::new();
        cleaning.add_uv("echo uv >> order; /bin/rm -r \"$4\"");
        cleaning.add_apt("echo apt >> order; /bin/rm \"${2#*=}/package\"");
        cleaning
    }

    pub fn add_uv(&mut self, script: &str) -> PathBuf {
        let cache = self.system.in_home(".cache/uv");
        self.system.fill(&cache, 20_000);
        self.system.add_user_program("uv", script);
        self.add(OwnerCommand::UvCacheClean);
        cache
    }

    pub fn add_apt(&mut self, script: &str) -> PathBuf {
        let archives = self.system.in_root(ARCHIVES);
        self.system.fill(&archives, 20_000);
        self.system.add_system_program("apt-get", script);
        self.add(OwnerCommand::AptClean);
        archives
    }

    pub fn add(&mut self, command: OwnerCommand) {
        for target in self.system.offer(command).unwrap() {
            self.workshop.add_item(Item {
                id: format!("owner:{}", command.name()),
                label: format!("label of {}", command.name()),
                ..describe_command(target)
            });
        }
    }

    pub fn add_cache(&mut self, folder: &Path) {
        let item = self.workshop.home.describe(folder);
        self.workshop.add_item(Item {
            id: folder.to_str().unwrap().into(),
            tool: Tool::Clean,
            ..item
        });
    }
}
