use deepwash_core::model::Tool;

use super::words::say_count;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WayOut {
    #[default]
    ForGood,
    ToTheTrash,
    InTwoWays,
    ByTasks,
}

impl WayOut {
    pub fn of(tool: Tool) -> Self {
        match tool {
            Tool::Clean
            | Tool::Docker
            | Tool::Purge
            | Tool::Installer
            | Tool::Uninstall
            | Tool::Analyze => Self::ForGood,
            Tool::Optimize => Self::ByTasks,
        }
    }

    pub fn of_recorded(tool: &str) -> Self {
        if tool == Tool::Optimize.name() {
            Self::ByTasks
        } else {
            Self::ForGood
        }
    }

    pub fn is_about_tasks(self) -> bool {
        self == Self::ByTasks
    }

    pub fn choose(self, removal: &'static str, task: &'static str) -> &'static str {
        match self {
            Self::ForGood | Self::ToTheTrash | Self::InTwoWays => removal,
            Self::ByTasks => task,
        }
    }

    pub fn count(self, count: usize) -> String {
        say_count(count, self.choose("item", "task"))
    }

    pub fn say_done(self) -> &'static str {
        self.choose("removed", "done")
    }

    pub fn say_that_nothing_is_ticked(self) -> &'static str {
        self.choose(
            "Nothing was removed, because no item is selected.\n",
            "Nothing was done, because no task is selected.\n",
        )
    }

    pub fn say_that_a_dry_run_wins(self) -> &'static str {
        self.choose(
            "Nothing was removed, because --dry-run wins over --apply.\n",
            "Nothing was done, because --dry-run wins over --apply.\n",
        )
    }

    pub fn say_that_nothing_went(self) -> &'static str {
        match self {
            Self::ForGood | Self::InTwoWays => "Nothing was removed.",
            Self::ToTheTrash => "Nothing was moved to the Trash.",
            Self::ByTasks => "Nothing was done.",
        }
    }

    pub fn say_what_is_impossible(self) -> &'static str {
        self.choose("nothing can be removed", "nothing can be done")
    }

    pub fn say_scanning(self) -> &'static str {
        self.choose(
            "Looking for what can be removed",
            "Looking at what this computer needs",
        )
    }

    pub fn say_to_wait_for_the_scan(self) -> &'static str {
        self.choose(
            "The scan is not complete yet. Items can be selected when their sizes are known.",
            "The checks are not complete yet. Tasks can be selected after the last answer.",
        )
    }

    pub fn say_that_there_is_nothing_to_review(self) -> &'static str {
        self.choose(
            "Nothing is selected, so there is nothing to review. Space selects the item at the cursor.",
            "Nothing is selected, so there is nothing to review. Space selects the task at the cursor.",
        )
    }
}
