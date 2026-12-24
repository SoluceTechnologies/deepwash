#![cfg(target_os = "linux")]

mod build_cache;
mod deepwash;
mod engine;
mod images;
mod programs;
mod refusals;
mod scenario;
mod throwaway;
mod two_repositories;
mod unable;
mod workshop;

use throwaway::find_throwaway_engine;

#[test]
fn a_real_engine_loses_only_what_was_agreed() {
    let Some(engine) = find_throwaway_engine() else {
        return;
    };
    scenario::play(&engine);
}
