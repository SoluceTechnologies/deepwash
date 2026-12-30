use std::fs;

use super::fixtures::{Sandbox, quote};
use crate::config::{Config, ConfigError, ThemeChoice, load};

#[test]
fn missing_config_is_default() {
    let sandbox = Sandbox::new();

    let loaded = load(&sandbox.dirs);

    assert_eq!(loaded.config, Config::default());
    assert_eq!(loaded.config.recent_days, 7);
    assert_eq!(loaded.config.stopped_days, 7);
    assert_eq!(loaded.config.cache_days, 7);
    assert!(loaded.broken.is_none());
}

#[test]
fn every_key_is_read() {
    let sandbox = Sandbox::new();
    let kept = sandbox.path("kept");
    sandbox.write_config(&format!(
        "keep = [{}, '~/client']\npurge_paths = ['~']\nrecent_days = 1\nstopped_days = 2\n\
         cache_days = 0\nthreads = 4\ntheme = 'dark'\nreduced_motion = true\n",
        quote(&kept)
    ));

    let loaded = load(&sandbox.dirs);

    assert!(loaded.broken.is_none(), "{:?}", loaded.broken);
    assert_eq!(
        loaded.config,
        Config {
            keep: vec![kept, sandbox.dirs.home.join("client")],
            purge_paths: vec![sandbox.dirs.home.clone()],
            recent_days: 1,
            stopped_days: 2,
            cache_days: 0,
            threads: Some(4),
            theme: ThemeChoice::Dark,
            reduced_motion: true,
        }
    );
}

#[test]
fn an_unknown_key_is_broken_and_the_other_keys_are_read() {
    let sandbox = Sandbox::new();
    for (key, nearest) in [
        ("kep", "Did you mean 'keep'?"),
        ("kept", "Did you mean 'keep'?"),
        ("Keep", "Did you mean 'keep'?"),
        ("recent-days", "Did you mean 'recent_days'?"),
        ("purge_path", "Did you mean 'purge_paths'?"),
        ("colour", "Correct it or remove it"),
    ] {
        sandbox.write_config(&format!("{key} = []\nrecent_days = 3\n"));
        let loaded = load(&sandbox.dirs);
        let problem = loaded.broken.unwrap().to_string();
        assert!(problem.contains(&format!("'{key}'")), "{problem}");
        assert!(problem.contains(nearest), "{problem}");
        assert_eq!(problem.contains("Did you mean"), key != "colour");
        assert_eq!(loaded.config.recent_days, 3);
    }
    sandbox.write_config("[extra]\nvalue = 1\n");
    assert!(load(&sandbox.dirs).broken.is_some());
}

#[test]
fn invalid_config_sets_broken() {
    let sandbox = Sandbox::new();
    sandbox.write_config("keep = [");

    let loaded = load(&sandbox.dirs);

    assert_eq!(loaded.config, Config::default());
    assert!(matches!(
        loaded.broken,
        Some(ConfigError::InvalidSyntax { .. })
    ));
}

#[test]
fn wrong_types_and_impossible_values_are_broken() {
    for line in [
        "keep = 'alone'",
        "keep = [1]",
        "[keep]",
        "purge_paths = true",
        "recent_days = 'seven'",
        "stopped_days = -1",
        "cache_days = 4294967296",
        "threads = 0",
        "theme = 'blue'",
        "reduced_motion = 1",
    ] {
        let sandbox = Sandbox::new();
        sandbox.write_config(line);

        let loaded = load(&sandbox.dirs);

        assert!(
            matches!(loaded.broken, Some(ConfigError::InvalidValue { .. })),
            "{line}: {:?}",
            loaded.broken
        );
        assert_eq!(loaded.config, Config::default(), "{line}");
    }
}

#[test]
fn a_broken_value_does_not_drop_the_readable_ones() {
    let sandbox = Sandbox::new();
    let kept = sandbox.path("kept");
    sandbox.write_config(&format!(
        "threads = 0\nkeep = [{}]\nrecent_days = 2\n",
        quote(&kept)
    ));

    let loaded = load(&sandbox.dirs);

    assert!(loaded.broken.is_some());
    assert_eq!(loaded.config.keep, [kept]);
    assert_eq!(loaded.config.recent_days, 2);
}

#[test]
fn a_relative_path_is_broken_and_not_silently_ignored() {
    for line in [
        "keep = ['client']",
        "keep = ['']",
        "purge_paths = ['../projects']",
        "keep = ['~other/client']",
    ] {
        let sandbox = Sandbox::new();
        sandbox.write_config(line);

        let loaded = load(&sandbox.dirs);

        assert!(
            matches!(loaded.broken, Some(ConfigError::RelativePath { .. })),
            "{line}: {:?}",
            loaded.broken
        );
    }
}

#[test]
fn an_unreadable_file_is_broken() {
    let sandbox = Sandbox::new();
    fs::create_dir_all(sandbox.config_file()).unwrap();

    let loaded = load(&sandbox.dirs);

    assert!(matches!(
        loaded.broken,
        Some(ConfigError::Unreadable { .. })
    ));
}

#[cfg(unix)]
#[test]
fn a_link_to_a_missing_file_is_broken() {
    let sandbox = Sandbox::new();
    fs::create_dir_all(&sandbox.dirs.config).unwrap();
    std::os::unix::fs::symlink(sandbox.path("gone"), sandbox.config_file()).unwrap();

    let loaded = load(&sandbox.dirs);

    assert!(matches!(
        loaded.broken,
        Some(ConfigError::Unreadable { .. })
    ));
}

fn assert_unreadable(sandbox: &Sandbox) {
    let loaded = load(&sandbox.dirs);

    assert!(
        matches!(loaded.broken, Some(ConfigError::Unreadable { .. })),
        "{:?}",
        loaded.broken
    );
}

#[cfg(unix)]
#[test]
fn a_config_folder_that_is_a_link_to_nothing_is_broken() {
    let sandbox = Sandbox::new();
    std::os::unix::fs::symlink(sandbox.path("gone"), &sandbox.dirs.config).unwrap();

    assert_unreadable(&sandbox);
}

#[test]
fn a_file_in_place_of_the_config_folder_is_broken() {
    let sandbox = Sandbox::new();
    fs::write(&sandbox.dirs.config, "").unwrap();

    assert_unreadable(&sandbox);
}

#[cfg(unix)]
#[test]
fn a_config_folder_below_a_closed_folder_is_broken() {
    use std::os::unix::fs::PermissionsExt;

    let mut sandbox = Sandbox::new();
    let closed = sandbox.path("closed");
    sandbox.dirs.config = closed.join("config");
    fs::create_dir(&closed).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    let is_really_closed = fs::read_dir(&closed).is_err();

    if is_really_closed {
        assert_unreadable(&sandbox);
    }

    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn a_config_folder_missing_on_several_levels_gives_defaults() {
    let mut sandbox = Sandbox::new();
    sandbox.dirs.config = sandbox.path("not").join("yet").join("config");

    let loaded = load(&sandbox.dirs);

    assert!(loaded.broken.is_none(), "{:?}", loaded.broken);
    assert_eq!(loaded.config, Config::default());
}

#[test]
fn a_path_with_a_parent_step_is_broken() {
    let sandbox = Sandbox::new();
    let escaping = quote(&sandbox.path("kept").join("..").join("other"));

    for line in [
        format!("keep = [{escaping}]"),
        format!("purge_paths = [{escaping}]"),
        "keep = ['~/../other']".to_string(),
    ] {
        sandbox.write_config(&line);

        let loaded = load(&sandbox.dirs);

        assert!(
            matches!(loaded.broken, Some(ConfigError::ParentStep { .. })),
            "{line}: {:?}",
            loaded.broken
        );
        assert!(loaded.config.keep.is_empty());
        assert!(loaded.config.purge_paths.is_empty());
    }
}
