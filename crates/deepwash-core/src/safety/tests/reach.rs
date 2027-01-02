use std::ffi::OsStr;
use std::path::Path;

use crate::platform::resolve_path;
use crate::safety::Reach;
use crate::safety::tests::fixtures::TemporaryHome;

#[test]
fn a_sandbox_holds_itself_and_leads_to_nothing_beside_it() {
    let home = TemporaryHome::new();
    let sandbox = home.create_folder("sandbox");
    let reach = Reach::choose(Some(sandbox.as_os_str()), None);
    assert_eq!(reach.root, resolve_path(&sandbox).unwrap());
    let above = sandbox.parent().unwrap();
    for (path, is_held, is_on_the_way) in [
        (sandbox.join("usr"), true, true),
        (sandbox.clone(), true, true),
        (above.to_path_buf(), false, true),
        (above.join("sandbox-beside"), false, false),
        (above.join("other"), false, false),
    ] {
        assert_eq!(reach.holds(&path), is_held, "{path:?}");
        assert_eq!(reach.holds_or_leads_to(&path), is_on_the_way, "{path:?}");
    }
}

#[test]
fn a_sandbox_that_cannot_be_used_holds_nothing() {
    for sandbox in ["", "relative", "/made-up/missing"] {
        let reach = Reach::choose(Some(OsStr::new(sandbox)), None);
        assert!(reach.has_a_sandbox());
        for path in ["/", "/usr", "relative", "/made-up/missing/draw"] {
            assert!(!reach.holds_or_leads_to(Path::new(path)), "{path}");
        }
        assert!(reach.find_folders_of_programs().unwrap().is_empty());
    }
}

#[test]
fn a_made_up_system_gives_its_own_programs_when_the_sandbox_holds_it() {
    let home = TemporaryHome::new();
    let system = home.create_folder("system");
    home.create_folder("system/usr/bin");
    let programs = system.join("usr").join("bin");
    let inside = Reach::choose(Some(home.dirs.home.as_os_str()), Some(system.clone()));
    assert_eq!(inside.root, system);
    assert_eq!(
        inside.find_folders_of_programs().unwrap(),
        programs.as_os_str()
    );
    let elsewhere = home.create_folder("elsewhere");
    let outside = Reach::choose(Some(elsewhere.as_os_str()), Some(system));
    assert!(outside.find_folders_of_programs().unwrap().is_empty());
    let free = Reach::everywhere_from(Path::new("/"));
    assert!(free.holds(Path::new("/usr")) && free.find_folders_of_programs().is_none());
}
