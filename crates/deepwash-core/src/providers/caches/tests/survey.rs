use std::fs;

use super::fixtures::Workshop;
use crate::model::CancelToken;
use crate::platform::Dirs;
use crate::providers::caches::survey::Survey;
use crate::safety::tests::fixtures::link_to_folder;

#[test]
fn what_holds_the_home_or_a_folder_of_deepwash_must_stay() {
    let workshop = Workshop::new(&[("tool", super::fixtures::TOOL)]);
    let link = workshop.outside("link-to-home");
    link_to_folder(&workshop.home, &link);
    fs::create_dir(workshop.outside("own")).unwrap();
    let dirs = Dirs {
        home: link,
        config: workshop.outside("own/config/deepwash"),
        state: workshop.outside("own/state/deepwash"),
        cache: workshop.outside("own/cache/deepwash"),
    };
    let cancel = CancelToken::new();
    workshop.with_surroundings(|surroundings| {
        let survey = Survey::new(&dirs, surroundings, &cancel);
        for path in [
            "",
            "home",
            "own",
            "own/config",
            "own/state/deepwash",
            "own/cache/deepwash/x",
        ] {
            let path = workshop.outside(path);
            assert!(survey.is_around_what_must_stay(&path), "{path:?}");
        }
        for path in ["home/.cache", "own/x", "own/cache/other", "home2"] {
            let path = workshop.outside(path);
            assert!(!survey.is_around_what_must_stay(&path), "{path:?}");
        }
    });
}
