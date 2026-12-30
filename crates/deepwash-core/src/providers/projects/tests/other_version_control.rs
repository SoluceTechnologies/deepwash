use std::fs;

use super::fixtures::{CACHE_TAG, Workshop};
use crate::model::Risk;

const MARKS: [(&str, &str); 7] = [
    (".svn/entries", "Subversion"),
    (".hg/requires", "Mercurial"),
    (".jj/repo", "Jujutsu"),
    (".bzr/format", "Bazaar"),
    ("_darcs/format", "Darcs"),
    ("CVS/Root", "CVS"),
    (".fslckout", "Fossil"),
];

fn write_dotnet_project(workshop: &Workshop, place: &str) {
    workshop.write(&format!("{place}/App.csproj"));
    workshop.write(&format!("{place}/bin/ThirdParty.dll"));
}

fn assert_data_because_of(workshop: &Workshop, place: &str, system: &str) {
    let found = workshop.scan();
    let item = found.get(workshop, place);
    assert_eq!(item.risk, Risk::Data, "{system}");
    assert!(!item.preselected, "{system}");
    let reasons = found.list_reasons(workshop, place);
    assert!(reasons[0].contains(system), "{system}: {reasons:?}");
}

#[test]
fn output_of_a_project_kept_in_another_system_than_git_is_data() {
    for (mark, system) in MARKS {
        for top in ["app", ".", "app/part"] {
            let workshop = Workshop::new();
            write_dotnet_project(&workshop, "app/part");
            workshop.write(&format!("{top}/{mark}"));
            assert_data_because_of(&workshop, "app/part/bin", system);
        }
    }
}

#[test]
fn a_mark_above_the_scanned_folder_counts_up_to_a_git_repository() {
    let workshop = Workshop::new();
    write_dotnet_project(&workshop, "outer/app");
    workshop.write("outer/.svn/entries");
    let scan = || workshop.scan_roots(&[workshop.path("outer/app")]);
    let found = scan();
    assert_eq!(found.get(&workshop, "outer/app/bin").risk, Risk::Data);
    workshop.start_repository("outer/app", "bin\n");
    assert!(scan().is_ticked(&workshop, "outer/app/bin"));
    assert!(workshop.scan().is_ticked(&workshop, "outer/app/bin"));
}

#[test]
fn a_git_repository_that_jujutsu_uses_too_is_an_ordinary_one() {
    let workshop = Workshop::new();
    write_dotnet_project(&workshop, "app");
    workshop.write("app/.jj/repo");
    workshop.start_repository("app", "bin\n");
    assert!(workshop.scan().is_ticked(&workshop, "app/bin"));
}

#[test]
fn a_mark_that_appeared_after_the_scan_refuses_the_removal() {
    for mark in ["app/.svn/entries", ".svn/entries"] {
        let workshop = Workshop::new();
        write_dotnet_project(&workshop, "app");
        let found = workshop.scan();
        let ticked = found.get(&workshop, "app/bin");
        workshop.ask_guard(ticked).unwrap();
        workshop.write(mark);
        let refusal = workshop.ask_guard(ticked).unwrap_err();
        assert!(refusal.contains("Subversion"), "{refusal}");
        let found = workshop.scan();
        let shown_as_data = found.get(&workshop, "app/bin");
        workshop.ask_guard(shown_as_data).unwrap();
        fs::remove_dir_all(workshop.path(mark).parent().unwrap()).unwrap();
    }
}

#[test]
fn a_repository_of_another_system_deep_inside_is_seen_too() {
    let workshop = Workshop::new();
    write_dotnet_project(&workshop, "app");
    workshop.write("app/bin/clone/.hg/requires");
    assert_data_because_of(&workshop, "app/bin", "Mercurial");
}

#[test]
fn a_folder_named_cvs_deep_inside_says_nothing() {
    let workshop = Workshop::new();
    write_dotnet_project(&workshop, "app");
    workshop.write("app/bin/package/CVS/Entries");
    assert!(workshop.scan().is_ticked(&workshop, "app/bin"));
}

#[test]
fn a_tagged_folder_with_a_working_copy_inside_is_no_cache() {
    let workshop = Workshop::new();
    workshop.write_text("tagged/CACHEDIR.TAG", CACHE_TAG);
    workshop.write("tagged/deep/data");
    assert!(workshop.scan().is_offered(&workshop, "tagged"));
    workshop.write("tagged/deep/.hg/requires");
    assert!(workshop.scan().items.is_empty());
}
