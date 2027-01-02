use super::add_bundle;
use crate::applications::macos::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Identifier, TraceKind};

const DRAW: &str = "Applications/Draw.app";

#[test]
fn identifiers_inside_a_bundle_are_kept_with_the_bundle_that_holds_them() {
    let machine = TestMachine::new();
    add_bundle(&machine, DRAW, "com.acme.draw");
    for (place, identifier) in [
        ("Frameworks/Draw Helper.app", "com.acme.draw.helper"),
        ("PlugIns/Share.appex", "com.acme.draw.share"),
        ("XPCServices/Update.xpc", "org.acme.update"),
        ("Library/LoginItems/Start.app", "com.acme.start"),
        (
            "Frameworks/A.framework/Versions/B/Deep.app",
            "com.acme.deep",
        ),
        ("Library/SystemExtensions/Disk.dext", "com.acme.disk"),
        ("Resources/Settings.prefPane", "com.acme.settings"),
        ("PlugIns/Filter.plugin", "com.acme.filter"),
        ("Resources/Loader.bundle", "com.acme.loader"),
    ] {
        add_bundle(&machine, &format!("{DRAW}/Contents/{place}"), identifier);
    }
    machine.link(&format!("{DRAW}/Contents/Loop.app"), "..");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    assert_eq!(installed.others.len(), 9);
    let update = find(&installed.others, "Update");
    let identifier = Identifier::BundleId("org.acme.update".into());
    assert_eq!(update.identifiers, [identifier]);
    assert_eq!(update.place, Some(machine.root.join(DRAW)));
}

#[test]
fn a_damaged_bundle_inside_another_is_a_doubt() {
    let machine = TestMachine::new();
    add_bundle(&machine, DRAW, "com.acme.draw");
    machine.write(
        &format!("{DRAW}/Contents/PlugIns/Share.appex/Contents/Info.plist"),
        "nothing",
    );
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
}

#[test]
fn a_bundle_inside_another_whose_name_can_match_no_file_is_no_doubt() {
    let machine = TestMachine::new();
    add_bundle(&machine, DRAW, "com.acme.draw");
    for (name, identifier) in [("Images", "Images"), ("Texts", "$(PRODUCT_NAME)")] {
        let inside = format!("{DRAW}/Contents/Resources/{name}.bundle");
        add_bundle(&machine, &inside, identifier);
    }
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert!(installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
}

#[test]
fn an_application_made_for_a_phone_is_read_behind_its_link() {
    let machine = TestMachine::new();
    machine.write(
        &format!("{DRAW}/Wrapper/Draw.app/Info.plist"),
        "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key>\
         <string>com.acme.phone</string></dict></plist>",
    );
    machine.link(&format!("{DRAW}/WrappedBundle"), "Wrapper/Draw.app");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    let identifier = Identifier::BundleId("com.acme.phone".into());
    assert_eq!(installed.applications[0].identifiers, [identifier]);
}

#[test]
fn the_inner_bundle_of_an_application_made_for_a_phone_stands_at_the_same_place() {
    let machine = TestMachine::new();
    machine.write(
        &format!("{DRAW}/Wrapper/Draw.app/Info.plist"),
        "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key>\
         <string>com.acme.phone</string></dict></plist>",
    );
    machine.link(&format!("{DRAW}/WrappedBundle"), "Wrapper/Draw.app");
    let installed = machine.list(list);
    let [outer, inner] = [&installed.applications[0], &installed.others[0]];
    assert_eq!(inner.identifiers, outer.identifiers);
    assert_eq!(inner.place, outer.place);
}

#[test]
fn a_folder_too_deep_to_be_read_is_told() {
    let machine = TestMachine::new();
    add_bundle(&machine, "Applications/A/B/C/D/Draw.app", "com.acme.draw");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    add_bundle(
        &machine,
        "Applications/1/2/3/4/5/6/7/8/9/X.app",
        "com.acme.x",
    );
    let installed = machine.list(list);
    assert_eq!(installed.unreadable.len(), 1);
    assert!(!installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
}

#[test]
fn a_framework_keeps_its_identifier_in_its_resources() {
    let machine = TestMachine::new();
    add_bundle(&machine, DRAW, "com.acme.draw");
    let framework = format!("{DRAW}/Contents/Frameworks/Kit.framework");
    machine.write(
        &format!("{framework}/Versions/A/Resources/Info.plist"),
        "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key>\
         <string>com.acme.kit</string></dict></plist>",
    );
    machine.link(&format!("{framework}/Versions/Current"), "A");
    machine.link(
        &format!("{framework}/Resources"),
        "Versions/Current/Resources",
    );
    let bare = format!("{DRAW}/Contents/Frameworks/Bare.framework/Bare");
    machine.write(&bare, "");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(list_names(&installed.others), ["Kit"]);
    let identifier = Identifier::BundleId("com.acme.kit".into());
    assert_eq!(installed.others[0].identifiers, [identifier]);
}

#[test]
fn a_damaged_framework_inside_a_bundle_is_no_doubt() {
    let machine = TestMachine::new();
    add_bundle(&machine, DRAW, "com.acme.draw");
    let framework = format!("{DRAW}/Contents/Frameworks/Kit.framework");
    machine.write(&format!("{framework}/Resources/Info.plist"), "nothing");
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert!(installed.can_tell_what_is_gone(TraceKind::BundleIdentifier));
}
