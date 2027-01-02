use super::fixtures::Workshop;
use crate::model::Risk;

const WEAK_NAMES: [&str; 4] = ["dist", "build", "coverage", "generated"];
const NOWHERE_ELSE: &str = "may hold something that exists nowhere else";

fn build_weak_folders(project: &str) -> Workshop {
    let mut workshop = Workshop::new();
    workshop.extra_names = vec!["generated".into()];
    workshop.write(&format!("{project}/package.json"));
    for name in WEAK_NAMES {
        workshop.write(&format!("{project}/{name}/output"));
    }
    workshop
}

#[test]
fn a_name_that_proves_little_is_data_without_a_repository() {
    let workshop = build_weak_folders("app");
    let found = workshop.scan();
    for name in WEAK_NAMES {
        let place = format!("app/{name}");
        assert!(found.is_offered(&workshop, &place), "{place}");
        assert!(!found.is_ticked(&workshop, &place), "{place}");
        assert_eq!(found.get(&workshop, &place).risk, Risk::Data, "{place}");
        let reasons = found.list_reasons(&workshop, &place);
        assert!(reasons[0].contains(NOWHERE_ELSE), "{reasons:?}");
        workshop.ask_guard(found.get(&workshop, &place)).unwrap();
    }
}

#[test]
fn a_name_that_proves_little_is_safe_when_git_ignores_it() {
    let workshop = build_weak_folders("app");
    workshop.start_repository("app", "dist\nbuild\ncoverage\ngenerated\n");
    let found = workshop.scan();
    for name in WEAK_NAMES {
        let place = format!("app/{name}");
        assert!(found.is_ticked(&workshop, &place), "{place}");
        assert_eq!(found.get(&workshop, &place).risk, Risk::Safe, "{place}");
    }
}

const STRONG_ROWS: [(&str, &str, Risk); 6] = [
    ("Cargo.toml", "target", Risk::Safe),
    ("package.json", "node_modules", Risk::Costly),
    ("package.json", ".next", Risk::Safe),
    ("setup.py", "__pycache__", Risk::Safe),
    ("App.csproj", "bin", Risk::Safe),
    ("Podfile", "Pods", Risk::Costly),
];

fn build_strong_rows(prepare: impl Fn(&Workshop, &str)) -> Workshop {
    let workshop = Workshop::new();
    for (marker, folder, _) in STRONG_ROWS {
        let project = format!("project-{}", folder.trim_start_matches('.'));
        workshop.write(&format!("{project}/{marker}"));
        workshop.write(&format!("{project}/{folder}/output"));
        prepare(&workshop, &project);
    }
    workshop
}

fn list_risks(workshop: &Workshop) -> Vec<Risk> {
    let found = workshop.scan();
    let places = STRONG_ROWS.map(|(_, folder, _)| {
        let project = folder.trim_start_matches('.');
        format!("project-{project}/{folder}")
    });
    places
        .iter()
        .map(|place| found.get(workshop, place).risk)
        .collect()
}

#[test]
fn any_row_that_git_does_not_ignore_or_says_nothing_about_is_data() {
    let not_ignored = build_strong_rows(|workshop, project| {
        workshop.start_repository(project, "");
    });
    let silent = build_strong_rows(|workshop, project| {
        workshop.write_text(&format!("{project}/.git"), "gitdir: /nowhere/at/all\n");
    });
    for workshop in [not_ignored, silent] {
        assert_eq!(list_risks(&workshop), [Risk::Data; 6]);
        for item in workshop.scan().items {
            let mut reasons = item.list_reasons_not_ticked();
            assert!(reasons.any(|reason| reason.contains("nowhere")), "{item:?}");
        }
    }
}

#[test]
fn a_row_with_a_marker_of_its_own_keeps_its_risk_otherwise() {
    let expected = STRONG_ROWS.map(|(_, _, risk)| risk);
    let without_repository = build_strong_rows(|_, _| {});
    assert_eq!(list_risks(&without_repository), expected);
    let ignored = build_strong_rows(|workshop, project| {
        let folder = project.trim_start_matches("project-");
        workshop.start_repository(project, &format!("{folder}/\n.{folder}/\n"));
    });
    assert_eq!(list_risks(&ignored), expected);
}
