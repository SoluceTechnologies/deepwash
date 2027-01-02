mod advice;
mod ages;
mod applications;
mod cache_rule;
mod choice;
mod confirmation;
mod end_requests;
mod engine_removal;
mod engine_summary;
mod engines;
mod fates;
mod findings;
mod headless;
mod journal;
mod leaving;
mod lock;
mod make_guard;
mod names;
mod observer;
mod order;
mod preparation;
mod question;
mod removal;
mod results;
mod rights;
mod stakes;
mod summary;
mod total;
mod verdict;
mod waiting;

pub use advice::{NOT_RUNNING, advise_to_start_any};
pub use ages::Age;
pub use applications::{
    LOSES_DATA, MAY_TAKE_MORE, WHAT_IS_STILL_THERE, compare_names, compare_sizes,
    hold_applications, is_an_application, is_left_behind, list_leftovers_inside,
    put_leftovers_below, say_what_it_takes, tell_namesakes_apart,
};
pub use cache_rule::find_rule;
pub use confirmation::{ask, show_list};
pub use engine_summary::EngineSummary;
pub use engines::EngineSearch;
pub use fates::{Fates, WHEN_THE_TRASH_FREES, goes_to_the_trash};
pub use findings::{Findings, ItemResult, RefusedChoice};
pub use headless::{Job, Work, run_headless, say_history_is_incomplete};
pub use journal::open_journal;
pub use leaving::{LEFT_AT_ONCE, say_what_goes_on};
pub use lock::take_lock;
pub use make_guard::MakeGuard;
pub use observer::Observer;
pub use preparation::find_items;
pub use question::{
    Agreement, describe_last_question, may_be_the_only_copy, say_what_may_be_unique,
};
pub use removal::{Done, Removal, list_tools_with_a_wrong_total, remove, remove_folders};
pub use results::Results;
pub use rights::{
    ask_for_rights, ask_for_rights_in_text, needs_a_password, say_why_a_password_is_asked,
    say_why_commands_need_it,
};
pub use stakes::{Stakes, find_kind, is_at};
pub use summary::{Counted, Reclaimable, Summary};
pub use total::{Answer, Total};
pub use verdict::judge;
pub use waiting::{
    PATIENCE, PROTECTED_FOLDERS_AWAITED, act_when_slow, say_what_an_uninstallation_does,
    say_what_is_awaited, say_what_still_runs, tell_when_slow,
};

#[cfg(test)]
mod tests;
