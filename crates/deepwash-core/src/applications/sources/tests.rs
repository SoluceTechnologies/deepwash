use super::gather;
use crate::applications::{Application, Installed, Source};

#[test]
fn a_search_that_stops_leaves_the_others_and_an_incomplete_list() {
    let whole = || Installed {
        applications: vec![Application::new(Source::Snap, "draw".into())],
        ..Installed::default()
    };
    let installed = gather(&[&|| panic!("made-up defect"), &whole]);
    assert_eq!(installed.applications.len(), 1);
    assert!(!installed.is_complete());
}
