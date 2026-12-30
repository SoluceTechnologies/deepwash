use crate::providers::projects::open_project::OpenProject;

const DEEP: usize = 200_000;

#[test]
fn a_project_tells_its_activity_only_when_everything_below_it_was_read() {
    let top = OpenProject::start_inside(None);
    let activity = top.promise_activity();
    let member = OpenProject::start_inside(Some(top.clone()));
    drop(top);
    assert_eq!(activity.get(), None);
    member.note_unread_part();
    drop(member);
    assert!(activity.get().unwrap().has_unread_part);
}

#[test]
fn very_many_projects_inside_each_other_need_no_deep_stack() {
    let mut project = OpenProject::start_inside(None);
    let activity = project.promise_activity();
    for _ in 0..DEEP {
        project = OpenProject::start_inside(Some(project));
    }
    project.note_unread_part();
    drop(project);
    assert!(activity.get().unwrap().has_unread_part);
}
