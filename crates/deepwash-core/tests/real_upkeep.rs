use std::collections::BTreeMap;
use std::env;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use deepwash_core::exec::OwnerTools;
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;
use deepwash_core::upkeep::{Need, check_upkeep};

const PERMISSION: &str = "DEEPWASH_TEST_REAL_UPKEEP";
const MUST_BE_KNOWN: &str = "DEEPWASH_TEST_KNOWN_UPKEEP";
const LONGEST_TIME: Duration = Duration::from_secs(12);

fn write_without_names(need: &Need) -> String {
    match need {
        Need::Needed(why) => format!("needed: {why}"),
        Need::NotNeeded(why) => format!("not needed: {why}"),
        Need::Unknown(why) => format!("not known: {why}"),
        Need::OnRequest => "on request".into(),
        Need::DoesNotApply(why) => format!("no meaning here: {why}"),
    }
}

#[test]
fn every_check_answers_on_this_computer() {
    if env::var_os(PERMISSION).is_none() {
        println!("NOT RUN: set {PERMISSION}=1 to check what this computer needs");
        return;
    }
    let dirs = Dirs::from_env().unwrap();
    let (sender, receiver) = mpsc::channel();
    let started = Instant::now();
    let tools = OwnerTools::of_this_computer();
    let cancel = CancelToken::new();
    let checks = thread::spawn(move || check_upkeep(&dirs, &tools, &cancel, &sender));
    let mut needs = BTreeMap::new();
    for finding in receiver {
        let (time, details) = (started.elapsed(), finding.details.len());
        let answer = write_without_names(&finding.need);
        println!(
            "{} after {time:?}: {answer} ({details} details)",
            finding.task.id
        );
        let earlier = needs.insert(finding.task.id, finding.need);
        assert_eq!(earlier, None, "{}", finding.task.id);
    }
    checks.join().unwrap();
    let time = started.elapsed();
    println!("checked {} tasks in {time:?}", needs.len());
    assert!(needs.len() >= 3);
    for id in env::var(MUST_BE_KNOWN)
        .unwrap_or_default()
        .split_whitespace()
    {
        let need = needs.get(id);
        let is_known = need.is_some_and(|need| !matches!(need, Need::Unknown(_)));
        assert!(is_known, "{id}: {need:?}");
    }
    assert!(time < LONGEST_TIME, "{time:?}");
}
