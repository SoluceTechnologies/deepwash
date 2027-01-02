use super::fixtures::{Workshop, write_aged_file};

fn write_project(workshop: &Workshop, folder: &str) {
    for file in ["package.json", "package-lock.json", "build.gradle"] {
        write_aged_file(&workshop.home.join(folder).join(file), "content", 30);
    }
    for file in ["node_modules/.package-lock.json", "build/output"] {
        write_aged_file(&workshop.home.join(folder).join(file), "content", 30);
    }
}

#[test]
fn installed_software_is_ignored() {
    let workshop = Workshop::new();
    for folder in [
        ".vscode/extensions/helper",
        ".nvm/versions/node/v22/lib/node_modules/npm",
        ".bun/install/global",
        ".local/share/JetBrains/Toolbox/apps/ide",
        ".claude/plugins/helper",
        "Android/Sdk/ndk/27",
        "Library/Application Support/Editor",
        "AppData/Local/Programs/Editor/resources/app",
        "go/pkg/mod/example.org/tool",
        "snap/editor/common",
        "scoop/apps/editor",
        "work/emsdk/upstream/emscripten",
        "work/Editor.app/Contents/Resources/app",
        "work/node-v22/lib/node_modules/npm",
        "work/miniforge/share/tool",
        "work/custom-environment/share/tool",
    ] {
        write_project(&workshop, folder);
    }
    write_aged_file(&workshop.path("miniforge/conda-meta/history"), "", 30);
    write_aged_file(&workshop.path("custom-environment/pyvenv.cfg"), "", 30);
    let found = workshop.scan_roots(std::slice::from_ref(&workshop.home));
    assert!(found.items.is_empty(), "{:#?}", found.list_ids());
}

#[test]
fn agent_worktrees_are_scanned() {
    let workshop = Workshop::new();
    write_project(&workshop, "work/app/.claude/worktrees/feature");
    write_project(&workshop, ".codex/worktrees/1a2b/app");
    let found = workshop.scan_roots(std::slice::from_ref(&workshop.home));
    for place in [
        "work/app/.claude/worktrees/feature",
        ".codex/worktrees/1a2b/app",
    ] {
        let expected = workshop.path_in_home(place).join("node_modules");
        let expected = expected.display().to_string();
        assert!(found.list_ids().contains(&expected.as_str()), "{expected}");
    }
    assert_eq!(found.items.len(), 4, "{:#?}", found.list_ids());
}

#[test]
fn a_root_inside_installed_software_is_refused_with_a_note() {
    let workshop = Workshop::new();
    write_project(&workshop, ".vscode/extensions/helper");
    let found = workshop.scan_roots(&[workshop.home.join(".vscode/extensions")]);
    assert!(found.items.is_empty());
    assert!(
        found.notes[0].contains("no projects are searched"),
        "{:?}",
        found.notes
    );
}

#[test]
fn the_same_names_away_from_home_are_ordinary_projects() {
    let workshop = Workshop::new();
    write_project(&workshop, "work/Library");
    write_project(&workshop, "work/mono/go/pkg");
    let found = workshop.scan();
    assert!(found.is_offered(&workshop, "Library/node_modules"));
    assert!(found.is_offered(&workshop, "mono/go/pkg/node_modules"));
}
