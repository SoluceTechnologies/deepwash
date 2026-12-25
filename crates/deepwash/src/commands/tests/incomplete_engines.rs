use std::fs;

use deepwash_core::exec::ApplyEvent;
use deepwash_core::model::{CancelToken, Filters, Plan, ScanEvent, Size};
use deepwash_core::providers::docker::plan::DockerOpts;
use deepwash_fake_engine::Reply;
use serde_json::json;

use super::fixtures::find_made_up_home_for_engines;
use super::two_engines::TwoEngines;
use crate::cli::ItemChoice;
use crate::run::{EngineSearch, Findings, Observer, Results, Summary, Work, find_items};
use crate::session::Session;

struct Deaf;

impl Observer for Deaf {
    fn note_detail(&mut self, _detail: &str) {}
    fn note_waiting(&mut self, _awaited: &str) {}
    fn note_found(&mut self, _event: &ScanEvent) {}
    fn follow_removal(
        &mut self,
        _plan: &Plan,
        _cancel: &CancelToken,
        _events: &std::sync::mpsc::Receiver<ApplyEvent>,
    ) -> Results {
        Results::new()
    }
}

fn look_at(engines: &TwoEngines) -> Findings {
    let work = Work::Engines(EngineSearch {
        endpoints: engines.list_endpoints(),
        options: DockerOpts {
            stopped_days: 7,
            cache_days: 7,
            all: false,
        },
    });
    let choice = (&ItemChoice::default(), Filters::default());
    let session = Session::open().unwrap();
    let found = find_items(&work, &session, choice, &mut Deaf, &CancelToken::new());
    found.unwrap().1
}

fn is_a_lower_bound(findings: &Findings) -> bool {
    let size = Summary::read(findings).could_be_freed.size;
    matches!(size, Size::AtLeast(_))
}

#[test]
fn an_engine_that_is_left_out_comes_first_and_makes_the_total_a_lower_bound() {
    let name = "commands::tests::incomplete_engines::an_engine_that_is_left_out_comes_first_and_makes_the_total_a_lower_bound";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let mut engines = TwoEngines::start();
    let folder = Session::open().unwrap().dirs.config;
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("config.toml"), "kepe = []").unwrap();
    let both = look_at(&engines);
    assert!(!both.plan.is_incomplete && !is_a_lower_bound(&both));
    engines.second.stop();
    let one = look_at(&engines);
    assert!(one.warnings[0].starts_with("one engine is left out"));
    assert!(one.warnings[1].contains("kepe"), "{:?}", one.warnings);
    assert!(is_a_lower_bound(&one));
}

#[test]
fn what_an_engine_does_not_tell_makes_the_total_a_lower_bound() {
    let name = "commands::tests::incomplete_engines::what_an_engine_does_not_tell_makes_the_total_a_lower_bound";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let broken = Reply::Json(500, json!({ "message": "broken" }));
    engines.first.reply("/system/df", broken);
    let found = look_at(&engines);
    assert!(found.plan.is_incomplete);
    assert!(found.plan.notes[0].contains("not available"));
    assert!(is_a_lower_bound(&found));
}
