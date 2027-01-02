mod analyze;
mod applications;
mod config;
mod engines;
mod facts;
mod history;
mod mark;
mod overview;
mod painter;
mod plan;
mod removal;
mod remove;
mod rules;
mod stakes;
mod status;
mod table;
mod touch_id;
mod update;
mod upkeep;

pub use analyze::{describe_analysis, name_entry, say_state};
pub use applications::name_state_of_an_application;
pub use config::describe_config;
pub use engines::{NOTHING_PASSES, has_a_size, name_engine, name_section};
pub use facts::{
    COMPOSE_PROJECT, VERSION, find_command, find_compose_project, find_fact, find_short_fact,
    list_facts, removes_one_path, say_what_else_changes, say_what_runs,
};
pub use history::{
    NO_REMOVAL_YET, describe_history, describe_record, list_results_of_run, name_run,
    name_tool_of_run, say_unreadable_lines,
};
pub use mark::Mark;
pub use overview::{
    COULD_BE_FREED, NOTHING_COULD_BE_FREED, TICKED, TO_THE_TRASH, describe_overview,
};
pub use painter::{ColourClues, Painter};
pub use plan::{NOTHING_FOUND, count_what_goes_and_stays, describe_plan, explain_mark, say_hidden};
pub use removal::{
    WHAT_WAS_NOT_LOOKED_AT, describe_report, describe_result, name_outcome, say_what_it_freed,
};
pub use remove::{describe_own_removal, describe_steps, write_question_about_deepwash};
pub use rules::{count_rules, describe_rules, explain_rule};
pub use stakes::{describe_stakes, say_own_files, say_volumes};
pub use status::{
    describe_status, list_facts_of_the_computer, name_measure, name_program, write_use,
};
pub use touch_id::describe_touch_id;
pub use update::{describe_installed, describe_newest};
pub use upkeep::{has_nothing_to_say, list_sentences};
