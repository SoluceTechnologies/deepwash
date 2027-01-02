use serde_json::Value;

use crate::support::MadeUpHome;

fn find_tool<'document>(document: &'document Value, name: &str) -> &'document Value {
    let tools = document["overview"]["tools"].as_array().unwrap();
    tools.iter().find(|tool| tool["tool"] == name).unwrap()
}

#[test]
fn the_overview_sums_what_clean_could_free_by_family() {
    let home = MadeUpHome::new();
    home.create_cache();
    home.create_costly_cache();
    let (code, document) = home.run_json(&["--no-tui"]);
    assert_eq!(code, 0);
    let clean = find_tool(&document, "clean");
    let families = clean["families"].as_array().unwrap();
    assert_eq!(families.len(), 1, "{clean}");
    assert_eq!(families[0]["family"], "dev");
    assert_eq!(families[0]["could_be_freed"], clean["could_be_freed"]);
    for name in ["docker", "purge", "installer"] {
        let tool = find_tool(&document, name);
        assert!(tool.get("families").is_none(), "{tool}");
    }
}

#[cfg(target_os = "linux")]
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build lists new installers"
)]
fn the_overview_says_that_installers_go_to_the_trash() {
    let home = MadeUpHome::new();
    home.create_cache();
    let (_, before) = home.run_json(&["--no-tui"]);
    assert_eq!(find_tool(&before, "installer")["goes_to_the_trash"], false);
    crate::installer::add_installer(&home, "a.deb");
    let (_, after) = home.run_json(&["--no-tui"]);
    assert_eq!(find_tool(&after, "installer")["goes_to_the_trash"], true);
    assert_eq!(find_tool(&after, "clean")["goes_to_the_trash"], false);
    let without = home.run(&["clean"]);
    let text = home.run(&["--no-tui"]).results;
    let (_, installer) = text.split_once("Installer  ").unwrap();
    let mut rows = installer.lines().skip(1);
    assert!(
        rows.next().unwrap().starts_with("  to the Trash "),
        "{text}"
    );
    let total = text
        .lines()
        .find(|line| line.starts_with("Total: "))
        .unwrap();
    let clean = without
        .results
        .lines()
        .find(|line| line.starts_with("Selected: "));
    let size = clean.unwrap().rsplit(", ").next().unwrap();
    assert!(total.contains(&format!("{size} could be freed")), "{total}");
}
