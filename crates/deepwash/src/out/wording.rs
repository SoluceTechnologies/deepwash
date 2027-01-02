use deepwash_core::model::Tool;

use super::words::say_count;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Wording {
    #[default]
    OfRemovals,
    OfTasks,
}

impl Wording {
    pub fn of(tool: Tool) -> Self {
        match tool {
            Tool::Clean | Tool::Docker | Tool::Purge | Tool::Installer | Tool::Analyze => {
                Self::OfRemovals
            }
            Tool::Optimize => Self::OfTasks,
        }
    }

    pub fn of_recorded(tool: &str) -> Self {
        if tool == Tool::Optimize.name() {
            Self::OfTasks
        } else {
            Self::OfRemovals
        }
    }

    pub fn is_about_tasks(self) -> bool {
        self == Self::OfTasks
    }

    pub fn choose(self, removal: &'static str, task: &'static str) -> &'static str {
        match self {
            Self::OfRemovals => removal,
            Self::OfTasks => task,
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

    pub fn say_how_to_apply(self) -> &'static str {
        self.choose(
            "Nothing was removed. Use --apply to remove.\n",
            "Nothing was done. Use --apply to do the selected tasks.\n",
        )
    }

    pub fn say_that_a_dry_run_wins(self) -> &'static str {
        self.choose(
            "Nothing was removed, because --dry-run wins over --apply.\n",
            "Nothing was done, because --dry-run wins over --apply.\n",
        )
    }

    pub fn say_that_nothing_happened(self) -> &'static str {
        self.choose("Nothing was removed.", "Nothing was done.")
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

    pub fn explain_what_cannot_be_kept(self) -> &'static str {
        self.choose(
            "The keep list holds folders only, not containers, images or volumes. Leave the item unselected, or start with 'deepwash docker --exclude IDENTIFIER'.",
            "The keep list holds folders only, and this task is about none. Leave it unselected.",
        )
    }

    pub fn write_title_of_the_review(self) -> &'static str {
        self.choose("Will be removed permanently", "Will be done")
    }

    pub fn say_what_is_at_work(self) -> &'static str {
        self.choose("Removing", "Doing now:")
    }

    pub fn name_the_progress(self) -> &'static str {
        self.choose("removing", "working")
    }

    pub fn name_the_last_key(self) -> &'static str {
        self.choose("remove", "start")
    }

    pub fn say_which_key_starts(self) -> &'static str {
        self.choose(
            "Press Enter or y to remove, Esc to go back.",
            "Press Enter or y to start, Esc to go back.",
        )
    }

    pub fn say_that_it_stops(self) -> &'static str {
        self.choose(
            "Stopping: what is being removed is finished first, the rest stays. Ctrl-C leaves at once, and may leave an item half removed.",
            "Stopping: the task at work is finished first, the others are not started. Ctrl-C leaves at once, and that task goes on without Deepwash.",
        )
    }
}
