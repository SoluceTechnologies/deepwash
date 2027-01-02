#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    ForGood,
    ToTheTrash,
    InBothWays,
}

pub struct WordsOfAWay {
    pub what_happens: &'static str,
    pub crumb: &'static str,
    pub key: &'static str,
    pub now: &'static str,
    pub nothing_went: &'static str,
    pub stopping: &'static str,
    pub enter_or_y: &'static str,
    pub only_y: &'static str,
    pub enter_does_not_count: &'static str,
}

const REMOVAL: WordsOfAWay = WordsOfAWay {
    what_happens: "Will be removed permanently",
    crumb: "removing",
    key: "remove",
    now: "Removing",
    nothing_went: "Nothing was removed.",
    stopping: "Stopping: what is being removed is finished first, the rest stays. Ctrl-C leaves at once, and may leave an item half removed.",
    enter_or_y: "Press Enter or y to remove, Esc to go back.",
    only_y: "Press y to remove, Esc to go back. Enter does not count here, because a selected item may exist nowhere else.",
    enter_does_not_count: "Enter does not count here, because a selected item may exist nowhere else. Press y to remove, Esc to go back.",
};

const TRASH: WordsOfAWay = WordsOfAWay {
    what_happens: "Will be moved to the Trash",
    crumb: "moving to the Trash",
    key: "move to the Trash",
    now: "Moving to the Trash:",
    nothing_went: "Nothing was moved to the Trash.",
    stopping: "Stopping: what is being moved to the Trash is finished first, the rest stays. Ctrl-C leaves at once.",
    enter_or_y: "Press Enter or y to move to the Trash, Esc to go back.",
    only_y: "Press y to move to the Trash, Esc to go back. Enter does not count here, because a selected item may exist nowhere else.",
    enter_does_not_count: "Enter does not count here, because a selected item may exist nowhere else. Press y to move to the Trash, Esc to go back.",
};

const BOTH: WordsOfAWay = WordsOfAWay {
    what_happens: "Will be removed permanently, except what goes to the Trash",
    ..REMOVAL
};

impl Way {
    pub fn words(self) -> &'static WordsOfAWay {
        match self {
            Self::ForGood => &REMOVAL,
            Self::ToTheTrash => &TRASH,
            Self::InBothWays => &BOTH,
        }
    }
}
