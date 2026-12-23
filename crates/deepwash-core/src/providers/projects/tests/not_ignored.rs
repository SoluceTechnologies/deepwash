use std::ffi::OsStr;
use std::fs;

use tempfile::TempDir;

use super::child_process::run_in_child;
use super::fixtures::{CACHE_TAG, Found, Workshop};

fn assert_unticked_as_not_ignored(workshop: &Workshop, found: &Found, relative: &str) {
    assert!(found.is_offered(workshop, relative), "{relative}");
    assert!(!found.is_ticked(workshop, relative), "{relative} is ticked");
    let reasons = found.list_reasons(workshop, relative);
    let expected = "neither tracks nor ignores";
    assert!(reasons[0].contains(expected), "{relative}: {reasons:?}");
}

#[test]
fn output_that_git_neither_tracks_nor_ignores_is_never_ticked() {
    let workshop = Workshop::new();
    workshop.write("net/App.csproj");
    workshop.write("net/bin/deploy.sh");
    workshop.write("java/build.gradle");
    workshop.write("java/build/output");
    workshop.write("maven/pom.xml");
    workshop.write("maven/target/output");
    for project in ["net", "java", "maven"] {
        workshop.start_repository(project, "");
    }
    let found = workshop.scan();
    for place in ["net/bin", "java/build", "maven/target"] {
        assert_unticked_as_not_ignored(&workshop, &found, place);
        workshop.ask_guard(found.get(&workshop, place)).unwrap();
    }
}

#[test]
fn outside_a_repository_nothing_needs_to_be_ignored() {
    let workshop = Workshop::new();
    workshop.write("maven/pom.xml");
    workshop.write("maven/target/output");
    assert!(workshop.scan().is_ticked(&workshop, "maven/target"));
}

#[test]
fn a_folder_that_ignores_all_it_holds_counts_as_ignored() {
    let workshop = Workshop::new();
    workshop.write("app/pyproject.toml");
    workshop.write("app/uv.lock");
    for (folder, text) in [
        (".venv", "*"),
        (
            "venv",
            "# Created by venv; see https://docs.python.org/3/library/venv.html\n*\n",
        ),
        (".pytest_cache", "# Created by pytest automatically.\n*\n"),
        (".mypy_cache", "# Automatically created by mypy\n*\n"),
        (".ruff_cache", "# Automatically created by ruff.\n*\n"),
    ] {
        workshop.write_text(&format!("app/{folder}/.gitignore"), text);
        workshop.write_text(&format!("app/{folder}/CACHEDIR.TAG"), CACHE_TAG);
        workshop.write(&format!("app/{folder}/deep/output"));
    }
    workshop.write("app/.venv/pyvenv.cfg");
    workshop.write("app/venv/pyvenv.cfg");
    workshop.start_repository("app", "");
    let found = workshop.scan();
    for folder in [
        ".venv",
        "venv",
        ".pytest_cache",
        ".mypy_cache",
        ".ruff_cache",
    ] {
        let place = format!("app/{folder}");
        let reasons = found.list_reasons(&workshop, &place);
        assert!(found.is_ticked(&workshop, &place), "{folder}: {reasons:?}");
    }
}

const ODD_NAME: &str = if cfg!(windows) {
    "kept name"
} else {
    "kept\nname"
};

#[test]
fn one_file_left_out_of_the_ignored_ones_is_enough_to_untick() {
    let workshop = Workshop::new();
    workshop.write("inner/pom.xml");
    workshop.write("inner/target/output");
    workshop.write(&format!("inner/target/{ODD_NAME}"));
    workshop.write_text("inner/target/.gitignore", "*\n!kept*\n");
    workshop.start_repository("inner", "");
    workshop.write("outer/App.csproj");
    workshop.write("outer/bin/output");
    workshop.write("outer/bin/deploy.sh");
    workshop.start_repository("outer", "bin/*\n!bin/deploy.sh\n");
    let found = workshop.scan();
    assert_unticked_as_not_ignored(&workshop, &found, "inner/target");
    assert_unticked_as_not_ignored(&workshop, &found, "outer/bin");
    fs::remove_file(workshop.path("outer/bin/deploy.sh")).unwrap();
    assert!(workshop.scan().is_ticked(&workshop, "outer/bin"));
}

#[test]
fn an_empty_folder_that_git_does_not_ignore_stays_refused() {
    let workshop = Workshop::new();
    workshop.write("app/package.json");
    fs::create_dir(workshop.path("app/dist")).unwrap();
    workshop.start_repository("app", "");
    let found = workshop.scan();
    assert!(
        found
            .explain_skip(&workshop, "app/dist")
            .contains("does not ignore")
    );
}

#[test]
fn the_ignore_file_of_the_user_counts() {
    let home = TempDir::new().unwrap();
    let ignored = home.path().join("ignored-everywhere");
    fs::write(&ignored, "target\n").unwrap();
    let shown = ignored.to_str().unwrap().replace('\\', "/");
    let settings = format!("[core]\n\texcludesFile = {shown}\n");
    fs::write(home.path().join(".gitconfig"), settings).unwrap();
    let nowhere = home.path().join("none");
    let variables: [(&str, &OsStr); 2] = [
        ("HOME", home.path().as_os_str()),
        ("XDG_CONFIG_HOME", nowhere.as_os_str()),
    ];
    let name = "providers::projects::tests::not_ignored::the_ignore_file_of_the_user_counts";
    run_in_child(name, &variables, || {
        let workshop = Workshop::new();
        workshop.write("app/Cargo.toml");
        workshop.write("app/target/output");
        workshop.start_repository("app", "");
        assert!(workshop.scan().is_ticked(&workshop, "app/target"));
    });
}
