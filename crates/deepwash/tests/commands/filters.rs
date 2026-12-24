use crate::support::{MadeUpHome, is_there};

#[test]
fn min_size_and_older_than_filter_items() {
    let home = MadeUpHome::new();
    let small = home.create_project_of("small", 90, 1_000);
    let big = home.create_project_of("big", 90, 3_000_000);
    let young = home.create_project_of("young", 20, 3_000_000);
    let filters = ["--min-size", "2M", "--older-than", "60"];

    let preview = home.run(&[&["purge"][..], &filters].concat());
    assert_eq!(preview.code, 0, "{}", preview.messages);
    assert!(preview.results.contains("big"));
    assert!(!preview.results.contains("small"), "{}", preview.results);
    assert!(!preview.results.contains("young"), "{}", preview.results);
    assert!(preview.results.contains("Hidden by the filters: 2 items"));

    let ran = home.run(&[&["purge", "--apply"][..], &filters].concat());
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&big));
    assert!(is_there(&small));
    assert!(is_there(&young));
}

#[test]
fn a_filter_wins_over_select() {
    let home = MadeUpHome::new();
    let small = home.create_project_of("small", 90, 1_000);
    let id = home.identify(&small);
    let ran = home.run(&["purge", "--apply", "--select", &id, "--min-size", "2M"]);
    assert_eq!(ran.code, 3, "{}", ran.results);
    assert!(ran.messages.contains("--min-size"), "{}", ran.messages);
    assert!(is_there(&small));

    let big = home.create_project_of("big", 90, 3_000_000);
    let ran = home.run(&["purge", "--apply", "--select", &id, "--min-size", "2M"]);
    assert_eq!(ran.code, 0, "{}", ran.results);
    assert!(is_there(&small));
    assert!(!is_there(&big));
}

#[test]
fn an_item_of_unknown_size_does_not_pass_a_filter() {
    let home = MadeUpHome::new();
    home.create_refused_project("refused");
    let show = |arguments: &[&str]| home.run(arguments).results.contains("[-]");
    assert!(show(&["purge"]));
    assert!(!show(&["purge", "--min-size", "0"]));
    assert!(!show(&["purge", "--older-than", "0"]));
}

#[test]
fn an_unusable_filter_is_a_usage_error() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    for filter in [
        ["--min-size", "big"],
        ["--min-size", "-1"],
        ["--older-than", "week"],
        ["--older-than", "-3"],
    ] {
        let ran = home.run(&[&["purge", "--apply"][..], &filter].concat());
        assert_eq!(ran.code, 2, "{filter:?}");
    }
    assert!(is_there(&target));
}
