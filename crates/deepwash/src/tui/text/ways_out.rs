use crate::out::way_out::WayOut;

pub fn say_what_will_happen(way_out: WayOut) -> &'static str {
    match way_out {
        WayOut::ForGood => "Will be removed permanently",
        WayOut::ToTheTrash => "Will be moved to the Trash",
        WayOut::InTwoWays => "Will be removed permanently, except what goes to the Trash",
        WayOut::ByTasks => "Will be done",
    }
}

pub fn say_what_happens_now(way_out: WayOut) -> &'static str {
    match way_out {
        WayOut::ForGood => "Removing",
        WayOut::ToTheTrash => "Moving to the Trash:",
        WayOut::InTwoWays => "Removing, or moving to the Trash:",
        WayOut::ByTasks => "Doing now:",
    }
}

pub fn say_which_keys(way_out: WayOut, is_enter_enough: bool) -> String {
    let does = name_the_act(way_out);
    if is_enter_enough {
        format!("Press Enter or y to {does}, Esc to go back.")
    } else {
        format!(
            "Press y to {does}, Esc to go back. Enter does not count here, because a selected item may exist nowhere else."
        )
    }
}

pub fn say_enter_does_not_count(way_out: WayOut) -> String {
    format!(
        "Enter does not count here, because a selected item may exist nowhere else. Press y to {}, Esc to go back.",
        name_the_act(way_out)
    )
}

pub fn name_the_act(way_out: WayOut) -> &'static str {
    match way_out {
        WayOut::ForGood => "remove",
        WayOut::ToTheTrash => "move to the Trash",
        WayOut::InTwoWays => "go on",
        WayOut::ByTasks => "start",
    }
}

pub fn name_the_removal(way_out: WayOut) -> &'static str {
    match way_out {
        WayOut::ForGood | WayOut::InTwoWays => "removing",
        WayOut::ToTheTrash => "moving to the Trash",
        WayOut::ByTasks => "working",
    }
}

pub fn say_how_it_stops(way_out: WayOut) -> &'static str {
    match way_out {
        WayOut::ForGood | WayOut::InTwoWays => {
            "Stopping: what is being removed is finished first, the rest stays. Ctrl-C leaves at once, and may leave an item half removed."
        }
        WayOut::ToTheTrash => {
            "Stopping: what is being moved to the Trash is finished first, the rest stays. Ctrl-C leaves at once."
        }
        WayOut::ByTasks => {
            "Stopping: the task at work is finished first, the others are not started. Ctrl-C leaves at once, and that task goes on without Deepwash."
        }
    }
}
