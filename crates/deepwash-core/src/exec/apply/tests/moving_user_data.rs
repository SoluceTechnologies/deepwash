use std::path::PathBuf;
use std::sync::Once;

use super::fixtures::Workshop;
use super::namespace::{may_mount, mount, unmount};
use crate::journal::Outcome;
use crate::model::Item;
use crate::safety::Guard;
use crate::safety::tests::browser_caches::CHROME;
use crate::safety::tests::fixtures::describe_folder;

struct TwoLayouts {
    user_data: PathBuf,
    decoy: PathBuf,
    second_name: PathBuf,
    inside_the_decoy: PathBuf,
}

impl TwoLayouts {
    fn hide_the_user_data_in_a_cache(&self) {
        mount(&self.decoy, &self.user_data);
        mount(&self.second_name, &self.inside_the_decoy);
    }

    fn show_the_usual_layout(&self) {
        unmount(&self.inside_the_decoy);
        unmount(&self.user_data);
    }
}

struct LayoutChangingGuard {
    layouts: TwoLayouts,
    change: Once,
}

impl Guard for LayoutChangingGuard {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        let layouts = &self.layouts;
        self.change
            .call_once(|| layouts.hide_the_user_data_in_a_cache());
        Ok(())
    }
}

#[test]
fn a_user_data_folder_that_moves_into_a_cache_during_the_run_keeps_its_files() {
    if !may_mount(
        module_path!(),
        "a_user_data_folder_that_moves_into_a_cache_during_the_run_keeps_its_files",
    ) {
        return;
    }
    let mut workshop = Workshop::with_projects(&["app"]);
    workshop.reads_real_mounts = true;
    let home = &workshop.home;
    let precious = ["Default/Network", "Default/Login Data"];
    for folder in precious {
        home.create_file(&format!("{CHROME}/{folder}/secret"));
    }
    home.create_folder("decoy/Default/Cache/x");
    let layouts = TwoLayouts {
        user_data: home.path(CHROME),
        decoy: home.path("decoy"),
        second_name: home.create_folder("second-name"),
        inside_the_decoy: home.path(&format!("{CHROME}/Default/Cache/x")),
    };
    mount(&layouts.user_data, &layouts.second_name);
    let second_name = layouts.second_name.clone();
    layouts.hide_the_user_data_in_a_cache();
    let root = layouts.inside_the_decoy.clone();
    for folder in precious {
        workshop.add_item(Item {
            id: folder.into(),
            blocked_by: vec!["app".into()],
            ..describe_folder(&root.join(folder), &root)
        });
    }
    layouts.show_the_usual_layout();
    workshop.guard_with(LayoutChangingGuard {
        layouts,
        change: Once::new(),
    });

    let applied = workshop.apply_everything();

    assert!(root.join("Default").exists());
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    for folder in precious {
        assert!(second_name.join(folder).join("secret").exists(), "{folder}");
        let reason = applied.explain_skip(folder);
        assert!(reason.contains("never removes"), "{reason}");
    }
    unmount(&root);
    unmount(&workshop.home.path(CHROME));
    unmount(&second_name);
}
