use std::path::{Path, PathBuf};

use crate::applications::linux::desktop_entries::{DesktopEntry, choose_name, describe};
use crate::applications::linux::exec_line::list_full_paths;

fn read(content: &str) -> Option<DesktopEntry> {
    describe(content, Path::new("/a.desktop"), "/a.desktop".into())
}

#[test]
fn a_hidden_desktop_entry_is_not_an_application() {
    let visible = "[Desktop Entry]\nType=Application\nName=Draw\n";
    assert_eq!(read(visible).unwrap().name.as_deref(), Some("Draw"));
    for line in ["NoDisplay=true", "Hidden=true", "NoDisplay = true"] {
        assert_eq!(read(&format!("{visible}{line}\n")), None, "{line}");
    }
    for other in ["", "[Desktop Entry]\nType=Link\n", "Type=Application\n"] {
        assert_eq!(read(other), None, "{other}");
    }
}

#[test]
fn only_the_main_group_describes_the_application() {
    let entry = "[Other]\nName=Wrong\n[Desktop Entry]\nName[fr]=Dessin\nName=Draw\n\
                 Type=Application\nExec=draw\n[Desktop Action new]\nNoDisplay=true\nExec=/x\n";
    let entry = read(entry).unwrap();
    assert_eq!(entry.name.as_deref(), Some("Draw"));
    assert_eq!(entry.programs, [] as [PathBuf; 0]);
}

#[test]
fn a_name_with_control_characters_is_cleaned() {
    let entry = "[Desktop Entry]\nType=Application\nName=A\u{1b}[2Jb\u{202e}c\\nd\n";
    let name = read(entry).unwrap().name.unwrap();
    assert!(!name.contains(char::is_control), "{name:?}");
    assert!(!name.contains('\u{202e}'), "{name:?}");
}

#[test]
fn the_full_paths_of_a_command_are_found() {
    for (command, paths) in [
        ("/opt/a/app %U", ["/opt/a/app"].as_slice()),
        ("env A=b /opt/a/app /etc/b", &["/opt/a/app", "/etc/b"]),
        ("\"/opt/my app/run\" --now", &["/opt/my app/run"]),
        (r#""/opt/\\$a/run""#, &["/opt/$a/run"]),
        (r"/opt/a\sb", &["/opt/a"]),
        ("app", &[]),
        ("", &[]),
    ] {
        let wanted: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        assert_eq!(list_full_paths(command), wanted, "{command}");
    }
}

#[test]
fn a_package_with_several_entries_keeps_its_own_name() {
    let describe = |file: &str, name: &str| DesktopEntry {
        file: file.into(),
        real_file: file.into(),
        name: Some(name.into()),
        programs: Vec::new(),
        command: None,
    };
    let writer = describe("/acme-writer.desktop", "Writer");
    let tables = describe("/acme-tables.desktop", "Tables");
    assert_eq!(choose_name("office", &[&writer]), "Writer");
    assert_eq!(choose_name("office", &[&writer, &tables]), "office");
    assert_eq!(choose_name("acme-tables", &[&writer, &tables]), "Tables");
}
