use super::build_cache;
use super::deepwash::Deepwash;
use super::engine::Engine;
use super::workshop::{Workshop, read_date, run_until_it_ends};

const FIRST_PODMAN_THAT_COUNTS_MANIFEST_LISTS: u32 = 5;
const ENOUGH_RUNS: usize = 3;

pub fn play(engine: &Engine) {
    let deepwash = Deepwash::new(engine);
    let workshop = Workshop::build(engine);
    announce("a preview changes nothing");
    preview(engine, &deepwash, &workshop);
    announce("the default selection");
    remove_the_default_selection(engine, &deepwash, &workshop);
    announce("a network that only a stopped container uses");
    remove_a_network_after_its_container(engine, &deepwash, &workshop);
    announce("an image with several names, and a volume");
    remove_what_is_named(engine, &deepwash, &workshop);
    announce("the build cache");
    build_cache::check(engine, &deepwash);
    announce("everything");
    remove_everything(engine, &deepwash);
}

fn announce(step: &str) {
    println!("\n=== {step} ===");
}

fn knows_unused_images(engine: &Engine) -> bool {
    let podman = engine.podman_version;
    podman.is_none_or(|version| version >= FIRST_PODMAN_THAT_COUNTS_MANIFEST_LISTS)
}

fn preview(engine: &Engine, deepwash: &Deepwash, workshop: &Workshop) {
    let before = engine.list_everything();
    let listed = deepwash.list(&["--stopped-older-than", "0"]);
    assert_eq!(engine.list_everything(), before);
    let notes = listed.document["notes"].to_string();
    assert!(!notes.contains("does not say its time"), "{notes}");
    assert!(listed.is_ticked("container", "stopped"));
    assert!(!listed.is_ticked("container", "running"));
    let is_expected = knows_unused_images(engine);
    assert_eq!(listed.is_ticked("image", &workshop.dangling), is_expected);
    assert_eq!(listed.is_ticked("image", &workshop.child), is_expected);
    let kept = [&workshop.image_that_runs, &workshop.with_names];
    for image in kept.into_iter().chain(&workshop.mounted) {
        assert!(!listed.is_ticked("image", image), "{image}");
    }
    for volume in ["kept-data", "running-data"] {
        assert!(!listed.is_ticked("volume", volume), "{volume}");
    }
    let network = listed.find("network", "only-stopped");
    assert_eq!(network["ticked"], false);
    assert!(network.to_string().contains("stopped"), "{network}");
}

fn remove_the_default_selection(engine: &Engine, deepwash: &Deepwash, workshop: &Workshop) {
    let is_parent_hidden = !engine.list_images(false).contains(&workshop.parent);
    let is_rebuilt_hidden = !engine.list_images(false).contains(&workshop.rebuilt);
    println!("Hidden: parent {is_parent_hidden}, rebuilt image {is_rebuilt_hidden}");
    let default = ["--stopped-older-than", "0"];
    deepwash.remove(&default).assert_success();

    assert!(!engine.has("/containers/stopped/json"));
    let is_removed = knows_unused_images(engine);
    assert_eq!(engine.has_image(&workshop.dangling), !is_removed);
    assert_eq!(engine.has_image(&workshop.child), !is_removed);
    let is_parent_kept = is_parent_hidden || !is_removed;
    assert_eq!(engine.has_image(&workshop.parent), is_parent_kept);
    assert_that_the_rest_is_there(engine, workshop);

    deepwash.remove(&default).assert_success();
    assert_eq!(engine.has_image(&workshop.parent), !is_removed);
    let last = deepwash.remove(&default);
    last.assert_success();
    assert_eq!(last.count_ticked(), 0);
    assert_that_the_rest_is_there(engine, workshop);
}

fn assert_that_the_rest_is_there(engine: &Engine, workshop: &Workshop) {
    let running = engine.read(&format!("/containers/{}/json", workshop.running));
    assert_eq!(running["State"]["Running"], true);
    let kept = [
        &workshop.image_that_runs,
        &workshop.image_that_stopped,
        &workshop.with_names,
        &workshop.rebuilt,
    ];
    for image in kept.into_iter().chain(&workshop.mounted) {
        assert!(engine.has_image(image), "{image}");
    }
    let volumes = engine.list_volumes();
    assert!(volumes.contains("kept-data") && volumes.contains("running-data"));
    assert!(engine.list_networks().contains("only-stopped"));
}

fn remove_a_network_after_its_container(engine: &Engine, deepwash: &Deepwash, workshop: &Workshop) {
    run_until_it_ends(engine, "stopped-again", &workshop.image_that_stopped);
    let listed = deepwash.list(&[]);
    let network = listed.identify("network", "only-stopped");
    let container = listed.identify("container", "stopped-again");
    deepwash.remove(&["--select", network, "--exclude", container]);
    assert!(engine.has("/containers/stopped-again/json"));
    assert!(engine.list_networks().contains("only-stopped"));

    let both = format!("{network},{container}");
    deepwash.remove(&["--select", &both]).assert_success();
    assert!(!engine.has("/containers/stopped-again/json"));
    assert!(!engine.list_networks().contains("only-stopped"));
}

fn remove_what_is_named(engine: &Engine, deepwash: &Deepwash, workshop: &Workshop) {
    let listed = deepwash.list(&[]);
    let image = listed.identify("image", &workshop.with_names);
    let volume = listed.identify("volume", "kept-data");
    let date = read_date(engine, "kept-data");
    assert_eq!(date, workshop.date_of_the_volume);
    let both = format!("{image},{volume}");
    deepwash.remove(&["--select", &both]).assert_success();
    for name in ["names:1", "names:2"] {
        assert!(!engine.has(&format!("/images/{name}/json")), "{name}");
    }
    assert!(!engine.has_image(&workshop.with_names));
    assert!(!engine.list_volumes().contains("kept-data"));
    assert!(engine.list_volumes().contains("running-data"));
}

fn remove_everything(engine: &Engine, deepwash: &Deepwash) {
    let refused = deepwash.remove(&["--all", "--confirm", "another-engine"]);
    assert_eq!(refused.code, 2);
    assert!(!engine.list_containers().is_empty());
    deepwash.remove_everything().assert_success();
    assert_eq!(engine.list_containers().len(), 0);
    assert_eq!(engine.list_volumes().len(), 0);
    let mut runs = (1..ENOUGH_RUNS).map(|_| deepwash.remove_everything());
    let last = runs.find(|run| run.count_ticked() == 0);
    last.expect("a run must find nothing left").assert_success();
    assert_eq!(engine.list_images(true).len(), 0);
}
