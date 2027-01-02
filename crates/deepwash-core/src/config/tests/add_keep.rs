use super::fixtures::{Sandbox, quote};
use crate::config::{ConfigError, add_keep, load};

#[test]
fn add_keep_creates_the_missing_file_and_folder() {
    let sandbox = Sandbox::new();
    let kept = sandbox.path("kept");

    add_keep(&sandbox.dirs, &kept).unwrap();

    let loaded = load(&sandbox.dirs);
    assert!(loaded.broken.is_none());
    assert_eq!(loaded.config.keep, [kept]);
}

#[test]
fn add_keep_preserves_comments() {
    let sandbox = Sandbox::new();
    let first = quote(&sandbox.path("first"));
    let second = sandbox.path("second");
    sandbox.write_config(&format!(
        "# mine\nrecent_days = 3 # short\n\nkeep = [\n    {first}, # client\n]\n\n# end\n"
    ));

    add_keep(&sandbox.dirs, &second).unwrap();

    let text = sandbox.read_config();
    let expected_start =
        format!("# mine\nrecent_days = 3 # short\n\nkeep = [\n    {first}, # client\n    ");
    assert!(text.starts_with(&expected_start), "{text}");
    assert!(text.ends_with(",\n]\n\n# end\n"), "{text}");
    assert_eq!(
        load(&sandbox.dirs).config.keep,
        [sandbox.path("first"), second]
    );
}

#[test]
fn a_comment_after_the_last_path_stays_beside_it() {
    let sandbox = Sandbox::new();
    let first = quote(&sandbox.path("first"));
    sandbox.write_config(&format!("keep = [\n  {first} # client\n]\n"));

    add_keep(&sandbox.dirs, &sandbox.path("second")).unwrap();

    let text = sandbox.read_config();
    let expected_start = format!("keep = [\n  {first}, # client\n  ");
    assert!(text.starts_with(&expected_start), "{text}");
    assert_eq!(load(&sandbox.dirs).config.keep.len(), 2);
}

#[test]
fn a_header_comment_stays_above_the_first_key() {
    let sandbox = Sandbox::new();
    sandbox.write_config("# my settings\n");

    add_keep(&sandbox.dirs, &sandbox.path("kept")).unwrap();

    let text = sandbox.read_config();
    assert!(text.starts_with("# my settings\nkeep = ["), "{text}");
}

#[test]
fn add_keep_adds_nothing_when_already_present() {
    let sandbox = Sandbox::new();
    let text = "keep = [ '~/client' ]\n";
    sandbox.write_config(text);

    add_keep(&sandbox.dirs, &sandbox.dirs.home.join("client")).unwrap();

    assert_eq!(sandbox.read_config(), text);
}

#[test]
fn add_keep_never_touches_a_broken_file() {
    let sandbox = Sandbox::new();
    let text = "keep = ['relative']\n";
    sandbox.write_config(text);

    let result = add_keep(&sandbox.dirs, &sandbox.path("kept"));

    assert!(matches!(result, Err(ConfigError::RelativePath { .. })));
    assert_eq!(sandbox.read_config(), text);
}

#[test]
fn add_keep_names_the_unknown_key_and_leaves_the_file() {
    let sandbox = Sandbox::new();
    sandbox.write_config("kept = []\n");
    let refused = add_keep(&sandbox.dirs, &sandbox.path("folder")).unwrap_err();
    assert!(refused.to_string().contains("'kept'"), "{refused}");
    assert_eq!(sandbox.read_config(), "kept = []\n");
}

#[test]
fn add_keep_refuses_a_relative_path() {
    let sandbox = Sandbox::new();

    let result = add_keep(&sandbox.dirs, "client".as_ref());

    assert!(matches!(result, Err(ConfigError::RelativePath { .. })));
    assert!(!sandbox.config_file().exists());
}

#[cfg(any(unix, windows))]
#[test]
fn add_keep_refuses_a_path_that_is_not_unicode() {
    let sandbox = Sandbox::new();
    #[cfg(unix)]
    let name: std::ffi::OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'a', 0xff]);
    #[cfg(windows)]
    let name: std::ffi::OsString = std::os::windows::ffi::OsStringExt::from_wide(&[0x61, 0xd800]);

    let result = add_keep(&sandbox.dirs, &sandbox.path("kept").join(name));

    assert!(matches!(result, Err(ConfigError::NotUnicode { .. })));
    assert!(!sandbox.config_file().exists());
}

#[test]
fn add_keep_refuses_a_path_with_a_parent_step() {
    let sandbox = Sandbox::new();

    let result = add_keep(&sandbox.dirs, &sandbox.path("kept").join(".."));

    assert!(matches!(result, Err(ConfigError::ParentStep { .. })));
    assert!(!sandbox.config_file().exists());
}

#[test]
fn simultaneous_additions_are_all_kept() {
    let sandbox = Sandbox::new();
    let paths: Vec<_> = (0..20)
        .map(|number| sandbox.path(&format!("kept-{number:02}")))
        .collect();

    std::thread::scope(|scope| {
        for path in &paths {
            let dirs = &sandbox.dirs;
            scope.spawn(move || add_keep(dirs, path).unwrap());
        }
    });

    let mut kept = load(&sandbox.dirs).config.keep;
    kept.sort();
    assert_eq!(kept, paths);
}
