use super::fixtures::Scene;
use crate::exec::trash::Trash;
use crate::platform::metadata;

#[test]
fn a_preview_of_what_can_go_makes_no_trash() {
    let scene = Scene::new();
    let identity = metadata(&scene.file).unwrap().identity;
    let trash = Trash::at(&scene.place);
    assert_eq!(trash.explain_why_it_stays(&scene.file, &identity), None);
    assert!(!scene.home.path(".local").exists());
    scene
        .take(&scene.home.create_file("Downloads/first"))
        .unwrap();
    assert_eq!(trash.explain_why_it_stays(&scene.file, &identity), None);
    assert_eq!(scene.list("files"), ["first"]);
}
