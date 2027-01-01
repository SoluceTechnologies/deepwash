use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use deepwash_bench::TemporaryTree;
use deepwash_core::config::Config;
use deepwash_core::model::{CancelToken, Provider, ScanEvent, State, Target};
use deepwash_core::platform::Mounts;
use deepwash_core::providers::Projects;
use deepwash_core::scan::Walker;

#[test]
fn generated_tree_finds_all_artifacts_and_no_trap() {
    let tree = TemporaryTree::generate(45_000, 9).unwrap();
    let home = tree.root().canonicalize().unwrap();
    let mounts = Arc::new(Mounts::load().unwrap());
    let projects = Projects {
        roots: vec![tree.root().to_path_buf()],
        mounts_left_out: Vec::new(),
        extra_names: Vec::new(),
        config: Config::default(),
        home: tree.root().to_path_buf(),
        walker: Arc::new(Walker::new(None, mounts).unwrap()),
    };
    let (sender, receiver) = mpsc::channel();
    projects.scan(&CancelToken::new(), &sender).unwrap();
    drop(sender);

    let mut offered = Vec::new();
    let mut ticked = Vec::new();
    for event in receiver {
        match event {
            ScanEvent::Item(item) if item.state == State::Available => {
                let Target::Path { path, .. } = item.target else {
                    panic!("{} is not a folder", item.label);
                };
                let real_path = path.canonicalize().unwrap();
                offered.push(real_path.strip_prefix(&home).unwrap().to_path_buf());
            }
            ScanEvent::Sized {
                id,
                preselected: true,
                ..
            } => ticked.push(PathBuf::from(id)),
            _ => {}
        }
    }
    offered.sort();
    assert_eq!(offered, tree.truth.artifacts);
    let environments_without_a_lock_file = 3;
    assert_eq!(
        ticked.len(),
        offered.len() - environments_without_a_lock_file
    );
    assert!(!ticked.iter().any(|path| path.ends_with(".venv")));
}
