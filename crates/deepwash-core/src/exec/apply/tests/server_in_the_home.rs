use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::namespace::{may_mount, mount, unmount};
use crate::platform::questions::WatchedPlace;
use crate::platform::{ServedMount, metadata};
use crate::safety::tests::fixtures::{GateOptions, TemporaryHome, describe_folder};
use crate::safety::{Gate, Overlap, Refusal};

struct Export {
    home: TemporaryHome,
    server: PathBuf,
    all: PathBuf,
}

impl Export {
    fn mount() -> Self {
        let home = TemporaryHome::new();
        let data = home.outer_folder().join("export/me/data");
        fs::create_dir_all(data.join("build/inside")).unwrap();
        fs::create_dir(data.with_file_name("other")).unwrap();
        let server = home.create_folder("somewhere/server");
        let all = home.outer_folder().join("all");
        fs::create_dir(&all).unwrap();
        mount(&data, &server);
        mount(data.parent().unwrap(), &all);
        Self { home, server, all }
    }

    fn describe(&self) -> ServedMount {
        ServedMount {
            place: self.server.clone(),
            device: metadata(&self.server).unwrap().identity.volume,
            identity: [Vec::new(), Vec::new(), Vec::new()],
        }
    }

    fn open_gate(&self, keep: &Path, served: Vec<ServedMount>) -> Gate {
        self.home.build_gate(GateOptions {
            keep: vec![keep.to_path_buf()],
            reads_real_mounts: true,
            served: Some(Arc::new(move || Ok(served.clone()))),
            ..GateOptions::default()
        })
    }

    fn check(&self, gate: &Gate, relative: &str) -> Result<(), Refusal> {
        let item = describe_folder(&self.all.join(relative), &self.all);
        gate.check(&item).map(|_| ())
    }
}

impl Drop for Export {
    fn drop(&mut self) {
        unmount(&self.all);
        unmount(&self.server);
    }
}

#[test]
fn a_kept_server_is_kept_under_its_name_on_another_mount() {
    if !may_mount(
        module_path!(),
        "a_kept_server_is_kept_under_its_name_on_another_mount",
    ) {
        return;
    }
    let export = Export::mount();
    for served in [Vec::new(), vec![export.describe()]] {
        let is_asked_at_once = served.is_empty();
        let watched = WatchedPlace::start(&export.server);
        let gate = export.open_gate(&export.server, served);
        if !is_asked_at_once {
            watched.assert_never_asked();
        }
        for (relative, expected) in [
            ("data", Overlap::Same),
            ("data/build", Overlap::Inside),
            ("data/build/inside", Overlap::Inside),
        ] {
            let outcome = export.check(&gate, relative);
            assert!(
                matches!(&outcome, Err(Refusal::Kept { overlap, .. }) if *overlap == expected),
                "{relative}: {outcome:?}"
            );
        }
        export.check(&gate, "other").unwrap();
    }
}

#[test]
fn a_kept_folder_deeper_in_a_server_is_kept_under_its_name_on_another_mount() {
    if !may_mount(
        module_path!(),
        "a_kept_folder_deeper_in_a_server_is_kept_under_its_name_on_another_mount",
    ) {
        return;
    }
    let export = Export::mount();
    for served in [Vec::new(), vec![export.describe()]] {
        let gate = export.open_gate(&export.server.join("build"), served);
        for relative in ["data/build", "data/build/inside"] {
            let outcome = export.check(&gate, relative);
            assert!(
                matches!(&outcome, Err(Refusal::Kept { .. })),
                "{relative}: {outcome:?}"
            );
        }
        export.check(&gate, "other").unwrap();
    }
}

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
