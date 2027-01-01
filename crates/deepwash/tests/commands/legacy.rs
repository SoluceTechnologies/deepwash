use crate::support::{MadeUpHome, is_there};

#[test]
fn old_forms_are_rejected() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    for (arguments, new_form) in [
        (&["purge", "-n", "x"][..], "--name NAME"),
        (&["purge", "-nx"], "--name NAME"),
        (&["purge", "-e"], "--apply"),
        (&["purge", "--execute"], "--apply"),
        (&["purge", "--select", "clean", "-e"], "--apply"),
        (&["purge", "-ey"], "--apply"),
        (&["purge", "-ye"], "--apply"),
        (&["purge", "--execute=true"], "--apply"),
        (&["purge", "-yn", "x"], "--name NAME"),
        (&["purge", "-m", "1G"], "--min-size SIZE"),
        (&["purge", "-m1G"], "--min-size SIZE"),
        (&["-m", "1G", "purge"], "--min-size SIZE"),
        (&["purge", "-s"], "deepwash clean"),
        (&["purge", "--system"], "deepwash clean"),
        (&["purge", "--system=true"], "deepwash clean"),
        (&["purge", "-se"], "--apply"),
        (&["history", "-e"], "--apply"),
        (&["docker", "-yf"], "deepwash docker --all --apply"),
        (&["docker", "-ivf"], "deepwash docker --all --apply"),
        (&["docker", "--full=true"], "deepwash docker --all --apply"),
        (&["docker", "-yi"], "--select ID"),
        (&["docker", "--images"], "--select ID"),
        (&["docker", "--volumes=true"], "--select ID"),
        (&["docker", "-f"], "deepwash docker --all --apply"),
        (&["docker", "--full"], "deepwash docker --all --apply"),
        (&["docker", "-i"], "--select ID"),
        (&["docker", "-v"], "--select ID"),
        (&["docker", "-iv"], "--select ID"),
        (&["docker", "-e"], "the new form is --apply"),
        (&["docker", "--execute"], "the new form is --apply"),
        (&["docker", "-ef"], "deepwash docker --all --apply"),
        (&["docker", "-m", "1G"], "--min-size SIZE"),
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 2, "{arguments:?}");
        assert!(
            ran.messages.contains(new_form),
            "{arguments:?} {}",
            ran.messages
        );
        assert!(ran.messages.contains("Nothing was removed"));
        assert!(ran.results.is_empty());
    }
    assert!(is_there(&target.join("debug").join("app")));
}

const CACHES: &str = "'deepwash clean'";
const PROJECTS: &str = "'deepwash purge PATH'";
const CACHES_APPLY: &str = "'deepwash clean --apply'";
const PROJECTS_APPLY: &str = "'deepwash purge PATH --apply'";

#[test]
fn every_form_of_clean_from_1_x_is_refused_and_removes_nothing() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let (cache, costly) = (home.create_cache(), home.create_costly_cache());
    for (arguments, new_forms) in [
        (&["clean", "."][..], &[PROJECTS][..]),
        (&["clean", "/tmp/x"], &[PROJECTS]),
        (&["clean", "docker"], &[PROJECTS]),
        (&["clean", "--", "/tmp/x"], &[PROJECTS]),
        (&["clean", "--", "-e"], &[PROJECTS]),
        (&["clean", ".", "--apply"], &[PROJECTS]),
        (&["--apply", "--yes", "clean", "."], &[PROJECTS]),
        (&["clean", "--apply", "--yes", "--", "."], &[PROJECTS]),
        (
            &["clean", "--min-size", "1", ".", "--apply"],
            &["PATH --min-size SIZE"],
        ),
        (&["c"], &[CACHES, PROJECTS]),
        (&["c", "--apply"], &[CACHES, PROJECTS]),
        (&["c", "."], &[PROJECTS]),
        (&["c", "-e"], &[CACHES_APPLY, PROJECTS_APPLY]),
        (&["clean", "-e"], &[CACHES_APPLY, PROJECTS_APPLY]),
        (&["clean", "--execute"], &[CACHES_APPLY, PROJECTS_APPLY]),
        (
            &["clean", "--execute=true"],
            &[CACHES_APPLY, PROJECTS_APPLY],
        ),
        (
            &["clean", "--apply", "-ye"],
            &[CACHES_APPLY, PROJECTS_APPLY],
        ),
        (&["-e", "clean"], &[CACHES_APPLY, PROJECTS_APPLY]),
        (&["clean", ".", "-e"], &[PROJECTS_APPLY]),
        (
            &["clean", "-n", "x"],
            &["'deepwash purge PATH --name NAME'"],
        ),
        (&["clean", "-nx"], &["'deepwash purge PATH --name NAME'"]),
        (
            &["clean", "--name", "x"],
            &["'deepwash purge PATH --name NAME'"],
        ),
        (&["clean", "--name=x", "--apply"], &["PATH --name NAME"]),
        (
            &["clean", "-m", "1G"],
            &["'deepwash clean --min-size SIZE'", "PATH --min-size SIZE"],
        ),
        (&["clean", "-m1G", "--apply"], &["clean --min-size SIZE"]),
        (&["clean", "-s"], &[CACHES]),
        (&["clean", "--system"], &[CACHES]),
        (&["clean", "-se"], &[CACHES_APPLY]),
        (&["clean", "-s", "--execute"], &[CACHES_APPLY]),
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 2, "{arguments:?}");
        for form in new_forms {
            assert!(
                ran.messages.contains(form),
                "{arguments:?} {}",
                ran.messages
            );
        }
        assert!(ran.messages.contains("Nothing was removed"));
        assert!(ran.results.is_empty(), "{arguments:?}");
    }
    for left in [&target, &cache, &costly] {
        assert!(is_there(left));
    }
    assert!(!is_there(&home.locate_dirs().state));
}

#[test]
fn an_old_form_is_refused_before_the_settings_are_read() {
    let home = MadeUpHome::new();
    home.write_config("keep = [");
    let ran = home.run(&["clean", "--execute"]);
    assert_eq!(ran.code, 2);
    assert!(!ran.messages.contains("TOML"), "{}", ran.messages);
}

#[test]
fn the_long_filters_of_2_x_are_accepted_by_clean() {
    let home = MadeUpHome::new();
    home.create_cache();
    for filter in [["--min-size", "1K"], ["--older-than", "1"]] {
        let ran = home.run(&[&["clean"][..], &filter].concat());
        assert_eq!(ran.code, 0, "{}", ran.messages);
        assert!(ran.results.contains("[x]"), "{}", ran.results);
    }
}

#[test]
fn a_path_that_looks_like_an_old_option_is_still_a_path() {
    let home = MadeUpHome::new();
    let ran = home.run(&["purge", "--", "-e"]);
    assert_eq!(ran.code, 2);
    assert!(ran.messages.contains("not a folder"), "{}", ran.messages);
}
