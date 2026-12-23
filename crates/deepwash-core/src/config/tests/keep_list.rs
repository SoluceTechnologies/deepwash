use std::path::Path;

use super::fixtures::{Sandbox, quote};
use crate::config::ConfigError;
use crate::config::keep_list::check_only_keep_grew;
use crate::config::parse::parse_config;

#[test]
fn an_edit_that_does_more_than_adding_the_path_is_refused() {
    let sandbox = Sandbox::new();
    let home = &sandbox.dirs.home;
    let file = sandbox.config_file();
    let added = sandbox.path("added");
    let line = format!("keep = [{}]\n", quote(&added));
    let before = parse_config("recent_days = 3\n", home, &file);
    let check = |updated: &str| check_only_keep_grew(&before, updated, &added, home, &file);

    assert!(check(&format!("recent_days = 3\n{line}")).is_ok());
    for updated in [
        "recent_days = 3\n# keep was swallowed".to_string(),
        line.clone(),
        format!("recent_days = 3\n{line}unknown = 1\n"),
        format!("recent_days = 3\n{line}{line}"),
    ] {
        let result = check(&updated);
        assert!(
            matches!(result, Err(ConfigError::UnsafeEdit { .. })),
            "{updated:?}: {result:?}"
        );
    }
    let relative = Path::new("relative");
    assert!(check_only_keep_grew(&before, &line, relative, home, &file).is_err());
}
