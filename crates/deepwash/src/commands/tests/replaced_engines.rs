use super::fixtures::find_made_up_home_for_engines;
use super::two_engines::TwoEngines;
use crate::exit::Exit;

const REPLACED: &str = "another container engine took the place";

#[test]
fn an_engine_replaced_during_the_question_loses_nothing() {
    let name =
        "commands::tests::replaced_engines::an_engine_replaced_during_the_question_loses_nothing";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let replace_the_first = || {
        engines.first.identify("another");
        Ok("y".into())
    };
    let applied = engines.talk_with(&["--apply"], Some(&replace_the_first));
    let applied = applied.unwrap();
    assert_eq!(engines.count_changes(), [0, 3], "{}", applied.results);
    assert_eq!(applied.results.matches(REPLACED).count(), 3);
    assert!(applied.results.contains("Removed 3 items"));

    let replace_both = || {
        engines.first.identify("one more");
        engines.second.identify("one more too");
        Ok("y".into())
    };
    let refused = engines.talk_with(&["--apply"], Some(&replace_both));
    assert_eq!(refused.unwrap().exit, Exit::Refused);
    assert_eq!(engines.count_changes(), [0, 3]);
}
