use std::fs;
use std::sync::Arc;

use super::namespace::{may_mount, mount, unmount};
use crate::platform::questions::WatchedPlace;
use crate::platform::{ServedMount, metadata};
use crate::safety::tests::fixtures::{GateOptions, TemporaryHome, describe_folder};
use crate::safety::{Overlap, Refusal};

#[test]
fn what_a_server_gives_to_the_home_is_kept_under_its_name_on_another_mount() {
    if !may_mount(
        module_path!(),
        "what_a_server_gives_to_the_home_is_kept_under_its_name_on_another_mount",
    ) {
        return;
    }
    let home = TemporaryHome::new();
    let data = home.outer_folder().join("export/me/data");
    fs::create_dir_all(data.join("build")).unwrap();
    fs::create_dir(data.with_file_name("other")).unwrap();
    let (server, all) = (
        home.create_folder("server"),
        home.outer_folder().join("all"),
    );
    fs::create_dir(&all).unwrap();
    mount(&data, &server);
    mount(data.parent().unwrap(), &all);
    let served = ServedMount {
        place: server.clone(),
        device: metadata(&server).unwrap().identity.volume,
        identity: [Vec::new(), Vec::new(), Vec::new()],
    };
    for served in [Vec::new(), vec![served]] {
        let is_asked_at_once = served.is_empty();
        let watched = WatchedPlace::start(&server);
        let gate = home.build_gate(GateOptions {
            reads_real_mounts: true,
            served: Some(Arc::new(move || Ok(served.clone()))),
            ..GateOptions::default()
        });
        if !is_asked_at_once {
            watched.assert_never_asked();
        }
        let refusal = gate.check(&describe_folder(&all.join("data"), &all));
        assert!(
            matches!(&refusal, Err(Refusal::Protected { folder, overlap: Overlap::Same, .. }) if *folder == server),
            "{refusal:?}"
        );
        for free in ["other", "data/build"] {
            gate.check(&describe_folder(&all.join(free), &all))
                .map(|_| ())
                .unwrap();
        }
    }
    unmount(&all);
    unmount(&server);
}
