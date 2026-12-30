use super::fixtures::{Workshop, set_age};
use super::records::NPM;
use super::workspaces::{NPM_LOCK, assert_no_record_covers, write_record};
use crate::model::{Item, Risk};

const MADE_BY_TOOLS: [&str; 16] = [
    "bin/python",
    "Scripts/python.exe",
    "include/python3.13/greenlet.h",
    "Include/site/greenlet.h",
    "lib/python3.13/site-packages/left.py",
    "Lib/site-packages/left.py",
    "lib64/python3.13/site-packages/left.py",
    "lib_pypy/left.py",
    "lib-python/left.py",
    "site-packages/left.py",
    "Library/bin/mkl.dll",
    "share/man/man1/tool.1",
    "etc/jupyter/settings.json",
    "man/man1/tool.1",
    "pip-selfcheck.json",
    "CACHEDIR.TAG",
];

fn create_environment(name: &str) -> Workshop {
    let workshop = Workshop::new();
    workshop.write("app/pyproject.toml");
    workshop.write("app/poetry.lock");
    workshop.write(&format!("app/{name}/pyvenv.cfg"));
    workshop.write(&format!("app/{name}/.gitignore"));
    workshop.write(&format!("app/{name}/.lock"));
    for file in MADE_BY_TOOLS {
        workshop.write(&format!("app/{name}/{file}"));
    }
    workshop
}

#[test]
fn what_the_tools_make_in_an_environment_raises_no_doubt() {
    for name in ["venv", ".venv"] {
        let workshop = create_environment(name);
        let place = format!("app/{name}");
        let found = workshop.scan();
        let reasons = found.list_reasons(&workshop, &place);
        assert!(found.is_ticked(&workshop, &place), "{reasons:?}");
    }
}

#[test]
fn work_put_into_an_environment_makes_it_data() {
    for (file, name) in [
        ("src/mine/main.py", "src"),
        ("main.py", "main.py"),
        ("notes/day.md", "notes"),
    ] {
        let workshop = create_environment("venv");
        let before = workshop.scan();
        let ticked = before.get(&workshop, "app/venv");
        workshop.ask_guard(ticked).unwrap();
        workshop.write(&format!("app/venv/{file}"));
        let expected = format!("it holds '{name}'");
        let refusal = workshop.ask_guard(ticked).unwrap_err();
        assert!(refusal.contains(&expected), "{refusal}");
        let found = workshop.scan();
        let item = found.get(&workshop, "app/venv");
        assert_eq!(item.risk, Risk::Data);
        assert!(!item.preselected);
        let reasons = found.list_reasons(&workshop, "app/venv");
        assert!(reasons[0].contains(&expected), "{reasons:?}");
        workshop.ask_guard(item).unwrap();
    }
}

#[test]
fn a_name_deeper_in_an_environment_says_nothing() {
    let workshop = create_environment("venv");
    workshop.write("app/venv/lib/python3.13/site-packages/tool/src/main.py");
    assert!(workshop.scan().is_ticked(&workshop, "app/venv"));
}

#[test]
fn the_environment_of_a_member_needs_a_lock_file_beside_it() {
    let workshop = Workshop::new();
    let lock = "version = 1

[manifest]
members = [\"app\", \"root\"]

[[package]]
name = \"app\"
version = \"1\"
source = { virtual = \"packages/app\" }
";
    workshop.write_text("mono/uv.lock", lock);
    workshop.write_text("mono/package-lock.json", NPM_LOCK);
    write_record(&workshop, ".package-lock.json", NPM);
    for project in ["mono", "mono/packages/app"] {
        workshop.write(&format!("{project}/pyproject.toml"));
        workshop.write(&format!("{project}/.venv/pyvenv.cfg"));
        workshop.write(&format!("{project}/.tox/py/output"));
        workshop.write(&format!("{project}/.nox/tests/output"));
    }
    let found = workshop.scan();
    for environment in [".venv", ".tox", ".nox"] {
        assert!(found.is_ticked(&workshop, &format!("mono/{environment}")));
        let of_member = format!("mono/packages/app/{environment}");
        assert!(found.is_offered(&workshop, &of_member));
        assert_no_record_covers(&workshop, &of_member);
    }
}

#[test]
fn the_reason_about_the_only_copy_comes_first_and_is_the_one_of_a_refusal() {
    let workshop = Workshop::new();
    workshop.write("app/pyproject.toml");
    workshop.write("app/.venv/pyvenv.cfg");
    set_age(&workshop.write("app/.venv/lib/recent.py"), 1);
    let shown_before = workshop.scan();
    workshop.write("app/.venv/src/mine.py");
    let found = workshop.scan();
    let reasons = found.list_reasons(&workshop, "app/.venv");
    assert_eq!(reasons.len(), 3, "{reasons:?}");
    for (reason, expected) in reasons.iter().zip(["'src'", "no lock file", "last 7 days"]) {
        assert!(reason.contains(expected), "{reasons:?}");
    }
    let refused = Item {
        preselected: true,
        ..shown_before.get(&workshop, "app/.venv").clone()
    };
    let refusal = workshop.ask_guard(&refused).unwrap_err();
    assert!(refusal.contains("'src'"), "{refusal}");
}
