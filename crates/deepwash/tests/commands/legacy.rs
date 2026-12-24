use crate::support::{MadeUpHome, is_there};

#[test]
fn old_forms_are_rejected() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    for (arguments, new_form) in [
        (&["clean", "-e"][..], "deepwash purge PATH --apply"),
        (&["clean", "--execute"], "deepwash purge PATH --apply"),
        (&["clean", "--execute", "."], "deepwash purge PATH --apply"),
        (&["clean", "--system"], "deepwash clean"),
        (&["clean", "."], "deepwash purge PATH"),
        (&["c", "."], "deepwash purge PATH"),
        (&["clean", "--name", "x"], "deepwash purge PATH --name NAME"),
        (&["purge", "-n", "x"], "--name NAME"),
        (&["purge", "-nx"], "--name NAME"),
        (&["purge", "-e"], "--apply"),
        (&["purge", "--execute"], "--apply"),
        (&["--select", "clean", "purge", "-e"], "--apply"),
        (&["history", "-e"], "--apply"),
        (&["docker", "-f"], "deepwash docker --all --apply"),
        (&["docker", "--full"], "deepwash docker --all --apply"),
        (&["docker", "-i"], "--select ID"),
        (&["docker", "-v"], "--select ID"),
        (&["docker", "-iv"], "--select ID"),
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

#[test]
fn commands_of_later_versions_say_so() {
    let home = MadeUpHome::new();
    let clean = home.run(&["clean"]);
    assert_eq!(clean.code, 2);
    assert!(clean.messages.contains("later beta"), "{}", clean.messages);
    let docker = home.run(&["docker"]);
    assert_eq!(docker.code, 2);
    assert!(docker.messages.contains("not available in this build"));
}

#[test]
fn a_path_that_looks_like_an_old_option_is_still_a_path() {
    let home = MadeUpHome::new();
    let ran = home.run(&["purge", "--", "-e"]);
    assert_eq!(ran.code, 2);
    assert!(ran.messages.contains("not a folder"), "{}", ran.messages);
}
