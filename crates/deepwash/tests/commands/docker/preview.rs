use deepwash_fake_engine::{RUNNING, STOPPED, Stock};

use super::support::{command, list_changes, run};
use crate::support::{MadeUpHome, NOTHING_REMOVED};

#[test]
fn docker_without_apply_removes_nothing() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    for arguments in [
        &[][..],
        &["--json"],
        &["--all"],
        &["--all", "--json"],
        &["--apply", "--dry-run"],
        &["--apply", "--dry-run", "--yes"],
        &["--all", "--apply", "--dry-run"],
        &[
            "--all",
            "--apply",
            "--dry-run",
            "--yes",
            "--confirm",
            &engine.host,
        ],
    ] {
        let ran = run(&home, &engine, arguments);
        assert_eq!(ran.code, 0, "{arguments:?} {}", ran.messages);
        assert_eq!(list_changes(&engine), [""; 0], "{arguments:?}");
        assert!(!home.locate_dirs().state.exists(), "{arguments:?}");
    }
    let plain = run(&home, &engine, &[]).results;
    assert_eq!(plain.lines().last(), Some(NOTHING_REMOVED));
    let dry = run(&home, &engine, &["--apply", "--dry-run"]).results;
    assert!(dry.contains("--dry-run wins over --apply"), "{dry}");
}

#[test]
fn the_list_says_what_a_removed_container_takes_with_it() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let shown = run(&home, &engine, &[]).results;
    let container = shown.lines().position(|line| line.contains("shop-web-1"));
    let row: Vec<&str> = shown.lines().skip(container.unwrap()).take(3).collect();
    let row = row.join("\n");
    for expected in [
        "[x]",
        "2.1 MB",
        "Stopped: 2024-03-01 10:20 UTC",
        "Own files: 2.1 MB",
        "Compose project: shop",
        &format!("container:{STOPPED}@"),
    ] {
        assert!(row.contains(expected), "{expected:?} is not in {row}");
    }
    let total = "Own files of the selected containers, lost for good: 2.1 MB";
    assert!(shown.contains(total), "{shown}");
}

#[test]
fn a_container_without_a_compose_project_says_so() {
    let home = MadeUpHome::new();
    let mut stock = Stock::usual();
    stock.containers[0]["Labels"] = serde_json::json!({});
    let shown = run(&home, &stock.serve(), &[]).results;
    assert!(shown.contains("Compose project: none"), "{shown}");
}

#[test]
fn the_kinds_follow_each_other_without_noise() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let shown = run(&home, &engine, &[]).results;
    let titles = [
        "\nDocker engine",
        "\nContainers\n",
        "\nImages\n",
        "\nNetworks\n",
        "\nNamed volumes\n",
        "\nAnonymous volumes\n",
        "\nBuild cache\n",
    ];
    let places: Vec<usize> = titles
        .iter()
        .map(|title| {
            assert_eq!(shown.matches(title).count(), 1, "{title:?} in {shown}");
            shown.find(title).unwrap()
        })
        .collect();
    assert!(places.is_sorted(), "{shown}");
    for noise in ["unknown age", " 0 B ", "full path"] {
        assert!(!shown.contains(noise), "{noise:?} in {shown}");
    }
    let (older, newer) = (shown.find("cache:older"), shown.find("cache:newer"));
    assert!(older.unwrap() < newer.unwrap(), "{shown}");
    let (big, small) = (shown.find("shop/web:1\n"), shown.find("tools:2"));
    assert!(big.unwrap() < small.unwrap(), "{shown}");
}

#[test]
fn an_identifier_copied_from_the_list_can_be_chosen_and_left_out() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let shown = run(&home, &engine, &[]).results;
    let find = |beginning: &str| {
        let mut lines = shown.lines().map(str::trim);
        lines.find(|line| line.starts_with(beginning)).unwrap()
    };
    let (tools, web) = (find("image:sha256:tools@"), find("container:5709ed"));
    let chosen = run(&home, &engine, &["--select", tools, "--exclude", web]);
    assert_eq!(chosen.code, 0, "{}", chosen.messages);
    let is_ticked = |name: &str| {
        let mut rows = chosen.results.lines();
        rows.any(|row| row.contains("[x]") && row.contains(name))
    };
    assert!(is_ticked("tools:2"), "{}", chosen.results);
    assert!(!is_ticked("shop-web-1"), "{}", chosen.results);
    let unknown = run(&home, &engine, &["--select", "web"]);
    assert_eq!(unknown.code, 2);
    assert!(
        unknown.messages.contains("identifier 'web'") && !unknown.messages.contains("full path"),
        "{}",
        unknown.messages
    );
}

#[test]
fn a_running_container_cannot_be_chosen() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let running = format!("container:{RUNNING}@{}", engine.host);
    let ran = run(&home, &engine, &["--apply", "--yes", "--select", &running]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.messages.contains("running"), "{}", ran.messages);
    let changes = list_changes(&engine);
    assert!(!changes.concat().contains(RUNNING), "{changes:?}");
}

#[test]
fn debug_names_the_engine_that_is_asked() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let output = command(&home, &engine, &["--debug"]).output().unwrap();
    let messages = String::from_utf8(output.stderr).unwrap();
    assert!(
        messages.contains("debug: asks the Docker engine"),
        "{messages}"
    );
}
