use super::fixtures::Removals;

#[test]
fn a_package_with_a_file_in_a_kept_folder_stays() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("paint", "");
    removals.install("data", "library").needs("data", "paint");
    removals.append("files/draw", "opt/draw\nopt/draw/tool\n");
    removals.append("files/data", "opt/shared/picture\n");
    removals
        .system
        .fill(&removals.system.in_root("opt/draw"), 1);
    removals
        .system
        .fill(&removals.system.in_root("opt/shared"), 1);
    for (kept, stays) in [
        ("opt/draw", ["draw"].as_slice()),
        ("opt/draw/tool", &["draw"]),
        ("opt/draw/mine", &[]),
        ("opt/shared", &["paint"]),
        ("opt", &["draw", "paint"]),
        ("opt/dra", &[]),
    ] {
        removals.workshop.keep = vec![removals.system.in_root(kept)];
        for name in ["draw", "paint"] {
            let why = removals.explain(name);
            assert_eq!(why.contains("keep list"), stays.contains(&name), "{kept}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_kept_folder_behind_a_link_counts_too() {
    use crate::safety::tests::fixtures::link_to_folder;

    let mut removals = Removals::with_apt();
    removals.install("draw", "");
    removals.append("files/draw", "lib/draw/tool\n");
    let real = removals.system.in_root("usr/lib/draw");
    removals.system.fill(&real, 1);
    std::fs::write(real.join("tool"), "").unwrap();
    link_to_folder(
        &removals.system.in_root("usr/lib"),
        &removals.system.in_root("lib"),
    );
    for kept in ["usr/lib/draw", "lib/draw"] {
        removals.workshop.keep = vec![removals.system.in_root(kept)];
        assert!(removals.explain("draw").contains("keep list"), "{kept}");
    }
}

#[test]
fn a_folder_kept_after_the_question_stops_the_removal() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "");
    removals.append("files/draw", "opt/draw/tool\n");
    removals.workshop.plan = removals.scan();
    removals.workshop.keep = vec![removals.system.in_root("opt/draw")];
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_skip(&removals.identify("draw"));
    assert!(why.contains("keep list"), "{why}");
    assert_eq!(removals.count_runs(), 0);
}
