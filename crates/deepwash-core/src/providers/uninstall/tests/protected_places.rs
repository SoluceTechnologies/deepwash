use super::fixtures::{make_bundle, make_flatpak, make_snap};
use super::protection::check_that_it_stays;
use crate::safety::System;

#[test]
fn protected_places_stay_on_every_system() {
    for snap in ["firefox", "bitwarden"] {
        check_that_it_stays(System::Linux, &make_snap(snap), &format!("snap/{snap}"));
    }
    let firefox = "org.mozilla.firefox";
    let place = format!(".var/app/{firefox}/cache");
    check_that_it_stays(System::Linux, &make_flatpak(false, firefox), &place);
    for (name, identifier, place) in [
        (
            "Docker",
            "com.docker.docker",
            "Library/Containers/com.docker.docker",
        ),
        (
            "Opera",
            "com.operasoftware.Opera",
            "Library/Application Support/com.operasoftware.Opera",
        ),
    ] {
        check_that_it_stays(System::MacOs, &make_bundle(name, identifier), place);
    }
}
