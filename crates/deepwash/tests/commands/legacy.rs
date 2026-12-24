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
        (&["clean", "-se"], "deepwash clean --apply"),
        (&["clean", "-em", "1G"], "--min-size SIZE --apply"),
        (&["clean", "-m1G", "."], "PATH --min-size SIZE"),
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

#[test]
fn a_command_of_a_later_version_says_so() {
    let home = MadeUpHome::new();
    let clean = home.run(&["clean"]);
    assert_eq!(clean.code, 2);
    assert!(clean.messages.contains("later beta"), "{}", clean.messages);
}

#[test]
fn a_path_that_looks_like_an_old_option_is_still_a_path() {
    let home = MadeUpHome::new();
    let ran = home.run(&["purge", "--", "-e"]);
    assert_eq!(ran.code, 2);
    assert!(ran.messages.contains("not a folder"), "{}", ran.messages);
}
