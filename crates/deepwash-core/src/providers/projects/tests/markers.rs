use super::fixtures::{CACHE_TAG, Workshop};
use crate::model::Risk;

struct Case {
    folder: &'static str,
    markers: &'static [&'static str],
    needs_git: bool,
    risk: Risk,
}

const fn safe(folder: &'static str, markers: &'static [&'static str]) -> Case {
    Case {
        folder,
        markers,
        needs_git: false,
        risk: Risk::Safe,
    }
}

const fn with_risk(risk: Risk, folder: &'static str, markers: &'static [&'static str]) -> Case {
    Case {
        risk,
        ..safe(folder, markers)
    }
}

const fn ignored(folder: &'static str, markers: &'static [&'static str]) -> Case {
    Case {
        needs_git: true,
        ..safe(folder, markers)
    }
}

const NODE: &[&str] = &["package.json"];
const NODE_WITH_LOCK: &[&str] = &["package.json", "yarn.lock"];

const CASES: &[Case] = &[
    safe("node_modules", NODE_WITH_LOCK),
    with_risk(Risk::Costly, "node_modules", NODE),
    safe(".next", NODE),
    safe(".nuxt", NODE),
    safe(".output", NODE),
    safe(".turbo", NODE),
    safe(".parcel-cache", NODE),
    safe(".svelte-kit", NODE),
    safe(".astro", NODE),
    safe(".angular", NODE),
    safe(".expo", NODE),
    safe("target", &["Cargo.toml"]),
    safe("target", &["pom.xml"]),
    safe(".venv", &[".venv/pyvenv.cfg", "uv.lock"]),
    with_risk(Risk::Costly, ".venv", &[".venv/pyvenv.cfg"]),
    safe("venv", &["venv/pyvenv.cfg", "poetry.lock"]),
    safe("__pycache__", &["pyproject.toml"]),
    safe(".pytest_cache", &["setup.py"]),
    safe(".mypy_cache", &["setup.cfg"]),
    safe(".ruff_cache", &["requirements.txt"]),
    with_risk(Risk::Costly, ".tox", &["tox.ini"]),
    with_risk(Risk::Costly, ".nox", &["noxfile.py"]),
    safe("build", &["build.gradle"]),
    safe("build", &["settings.gradle.kts"]),
    safe(".gradle", &["settings.gradle"]),
    safe(".cxx", &["build.gradle.kts"]),
    ignored("dist", NODE),
    ignored("build", NODE),
    ignored("coverage", &["pyproject.toml"]),
    with_risk(Risk::Costly, "vendor", &["composer.json", "composer.lock"]),
    safe("bin", &["App.csproj"]),
    safe("obj", &["App.fsproj"]),
    safe(".dart_tool", &["pubspec.yaml"]),
    safe(".zig-cache", &["build.zig"]),
    safe("zig-out", &["build.zig"]),
    safe(".build", &["Package.swift"]),
    with_risk(Risk::Costly, "Pods", &["Podfile"]),
    safe("DerivedData", &["App.xcodeproj/project.pbxproj"]),
    with_risk(Risk::Costly, ".terraform", &["main.tf"]),
    with_risk(Risk::Data, ".terragrunt-cache", &["terragrunt.hcl"]),
    safe("_build", &["mix.exs"]),
    safe("_build", &["dune-project"]),
    with_risk(Risk::Costly, "deps", &["mix.exs"]),
    safe(".stack-work", &["stack.yaml"]),
    safe("dist-newstyle", &["app.cabal"]),
];

fn build_case(workshop: &Workshop, case: &Case, project: &str) {
    workshop.write(&format!("{project}/{}/lib/output", case.folder));
    if case.needs_git {
        workshop.start_repository(project, &format!("{}/\n", case.folder));
    }
}

#[test]
fn each_row_is_offered_with_its_marker() {
    let workshop = Workshop::new();
    for (index, case) in CASES.iter().enumerate() {
        let project = format!("project-{index}");
        build_case(&workshop, case, &project);
        for marker in case.markers {
            workshop.write(&format!("{project}/{marker}"));
        }
    }
    let found = workshop.scan();
    for (index, case) in CASES.iter().enumerate() {
        let place = format!("project-{index}/{}", case.folder);
        assert!(found.is_offered(&workshop, &place), "{place}");
        assert_eq!(found.get(&workshop, &place).risk, case.risk, "{place}");
        if case.risk != Risk::Safe {
            assert!(!found.is_ticked(&workshop, &place), "{place}");
        }
    }
    assert_eq!(found.items.len(), CASES.len(), "{:#?}", found.list_ids());
}

#[test]
fn no_row_is_offered_without_its_marker() {
    let workshop = Workshop::new();
    for (index, case) in CASES.iter().enumerate() {
        build_case(&workshop, case, &format!("project-{index}"));
    }
    assert!(workshop.scan().items.is_empty());
}

#[test]
fn a_marker_of_another_ecosystem_proves_nothing() {
    let workshop = Workshop::new();
    for (index, case) in CASES.iter().enumerate() {
        let project = format!("project-{index}");
        workshop.write(&format!("{project}/{}/output", case.folder));
        workshop.write(&format!("{project}/go.mod"));
    }
    let found = workshop.scan();
    let any_project_will_do = [
        "__pycache__",
        ".pytest_cache",
        ".mypy_cache",
        ".ruff_cache",
        ".tox",
        ".nox",
        "dist",
        "build",
        "coverage",
    ];
    for item in &found.items {
        assert!(
            any_project_will_do.contains(&item.label.as_str()),
            "{}",
            item.id
        );
        assert!(item.label != "dist" || !item.preselected);
    }
}

#[test]
fn vendor_needs_its_lock_file_beside_composer_json() {
    let workshop = Workshop::new();
    workshop.write("php/composer.json");
    workshop.write("php/vendor/package/file.php");
    workshop.write("go/go.mod");
    workshop.write("go/vendor/module/file.go");
    assert!(workshop.scan().items.is_empty());
}

#[test]
fn vendor_and_pods_are_costly() {
    let workshop = Workshop::new();
    workshop.write("php/composer.json");
    workshop.write("php/composer.lock");
    workshop.write("php/vendor/package/file.php");
    workshop.write("app/Podfile");
    workshop.write("app/Podfile.lock");
    workshop.write("app/Pods/Pod/file.m");
    let found = workshop.scan();
    for place in ["php/vendor", "app/Pods"] {
        assert_eq!(found.get(&workshop, place).risk, Risk::Costly);
        assert!(!found.is_ticked(&workshop, place));
        assert_eq!(found.list_reasons(&workshop, place).len(), 1, "{place}");
    }
}

#[test]
fn cachedir_tag_with_valid_signature_is_offered() {
    let workshop = Workshop::new();
    workshop.write_text("tool/output/CACHEDIR.TAG", CACHE_TAG);
    workshop.write("tool/output/deep/data");
    workshop.write_text("late/output/CACHEDIR.TAG", &format!("\n{CACHE_TAG}"));
    workshop.write_text("short/output/CACHEDIR.TAG", "Signature: 8a477f59");
    workshop.write_text("folder/output/CACHEDIR.TAG/file", CACHE_TAG);
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    assert!(found.is_offered(&workshop, "tool/output"));
    assert!(!found.is_ticked(&workshop, "tool/output"));
}

#[test]
fn a_tag_on_a_project_or_on_the_scanned_folder_does_not_make_it_a_cache() {
    let workshop = Workshop::new();
    workshop.write_text("CACHEDIR.TAG", CACHE_TAG);
    workshop.write_text("app/CACHEDIR.TAG", CACHE_TAG);
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    workshop.write_text("repository/CACHEDIR.TAG", CACHE_TAG);
    workshop.write("repository/notes.txt");
    workshop.start_repository("repository", "");
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    assert!(found.is_offered(&workshop, "app/target"));
}

#[test]
fn a_folder_named_like_a_marker_proves_nothing() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml/file");
    workshop.write("app/target/output");
    workshop.write("web/package.json/file");
    workshop.write("web/node_modules/package/index.js");
    workshop.write("python/.venv/pyvenv.cfg/file");
    assert!(workshop.scan().items.is_empty());
}

#[test]
fn python_caches_are_found_deep_inside_their_project_only() {
    let workshop = Workshop::new();
    workshop.write("app/pyproject.toml");
    workshop.write("app/source/package/__pycache__/module.pyc");
    workshop.write("scripts/__pycache__/script.pyc");
    let found = workshop.scan();
    assert_eq!(found.items.len(), 1);
    let item = found.get(&workshop, "app/source/package/__pycache__");
    assert!(item.preselected);
    assert!(item.group.ends_with("app"), "{}", item.group);
}
