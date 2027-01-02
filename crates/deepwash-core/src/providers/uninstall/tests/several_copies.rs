use super::fixtures::{
    TestHome, list_all, list_one, make_flatpak, make_snap, make_store_application,
};
use crate::applications::Application;
use crate::providers::uninstall::LeftoverKind;
use crate::safety::System;

#[test]
fn two_flatpak_installations_of_one_application_keep_its_data() {
    let home = TestHome::with(&[".var/app/org.acme.Draw/cache/file"]);
    let system = make_flatpak(false, "org.acme.Draw");
    let own = make_flatpak(true, "org.acme.Draw");
    for other in [own, system.clone()] {
        let installed = list_all(&[system.clone(), other.clone()]);
        for application in [&system, &other] {
            assert_eq!(home.list(System::Linux, application, &installed), []);
        }
    }
    let home = TestHome::with(&[
        ".var/app/org.acme.Draw/file",
        ".var/app/org.acme.Draw.Devel/file",
    ]);
    let close = make_flatpak(true, "org.acme.Draw.Devel");
    let installed = list_all(&[system, close.clone()]);
    let own = (".var/app/org.acme.Draw.Devel".into(), LeftoverKind::Data);
    assert_eq!(home.list(System::Linux, &close, &installed), [own]);
}

#[test]
fn each_instance_of_a_snap_has_its_own_folder() {
    let home = TestHome::with(&["snap/draw/file", "snap/draw_work/file", "snap/drawing/file"]);
    let draw = make_snap("draw");
    let work = make_snap("draw_work");
    let installed = list_all(&[draw.clone(), work.clone(), make_snap("drawing")]);
    let own = [("snap/draw".to_string(), LeftoverKind::Data)];
    assert_eq!(home.list(System::Linux, &draw, &installed), own);
    let own = [("snap/draw_work".to_string(), LeftoverKind::Data)];
    assert_eq!(home.list(System::Linux, &work, &installed), own);
}

#[test]
fn a_store_family_that_another_entry_has_stays() {
    let family = "Acme.Draw_0123456789abc";
    let home = TestHome::with(&["AppData/Local/Packages/Acme.Draw_0123456789abc/file"]);
    let draw = make_store_application(family);
    let mut installed = list_one(&draw);
    installed.others = vec![Application {
        place: Some("C:/Program Files/WindowsApps/other".into()),
        ..make_store_application(&family.to_uppercase())
    }];
    assert_eq!(home.list(System::Windows, &draw, &installed), []);
}
