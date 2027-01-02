use crate::exec::owner::answer::{self, Answer, is_snap_name, read_revision};
use crate::exec::owner::row::Reading;

const TITLE: &str = "Name  Version  Rev  Tracking  Publisher  Notes\n";

fn read_answer(reading: Reading, answer: &[u8]) -> Result<Answer, &'static str> {
    answer::read_answer(reading, answer, "")
}

fn list_old_snaps(lines: &[&str]) -> Vec<Vec<String>> {
    let answer = format!("{TITLE}{}\n", lines.join("\n"));
    let answer = read_answer(Reading::OldSnapRevisions, answer.as_bytes()).unwrap();
    answer.going.into_iter().map(|going| going.values).collect()
}

#[test]
fn only_a_revision_older_than_the_active_one_is_old() {
    let found = list_old_snaps(&[
        "firefox  131.0  5014  latest/stable  mozilla**  disabled",
        "firefox  132.0  5187  latest/stable  mozilla**  -",
        "code  1.90  160  latest/stable  vscode**  disabled,classic",
        "code  1.91  162  latest/stable  vscode**  classic",
    ]);
    assert_eq!(found, [["firefox", "5014"], ["code", "160"]]);
}

#[test]
fn a_program_that_is_switched_off_and_a_revision_left_by_a_revert_stay() {
    let found = list_old_snaps(&[
        "vlc  3.0  200  latest/stable  videolan**  disabled",
        "vlc  3.1  210  latest/stable  videolan**  disabled",
        "gimp  2.10  400  latest/stable  snapcrafters*  -",
        "gimp  3.0  480  latest/stable  snapcrafters*  disabled",
    ]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn what_is_shown_of_a_revision_holds_the_active_one_too() {
    let old = "vlc  3.0  200  latest/stable  videolan**  disabled";
    let active = "vlc  3.1  210  latest/stable  videolan**  -";
    let answer = format!("{TITLE}{old}\n{active}\n");
    let answer = read_answer(Reading::OldSnapRevisions, answer.as_bytes()).unwrap();
    assert_eq!(answer.going[0].compared, format!("{old}\n{active}"));
    assert_eq!(answer.going[0].told, ["vlc 3.0, revision 200"]);
}

#[test]
fn a_snap_name_with_an_option_form_is_refused() {
    for name in [
        "--purge", "-a", "a b", "a;b", "a/b", "", "A", "a_", "a_b_c", "a--b", "a\u{e9}", "a\nb",
    ] {
        assert!(!is_snap_name(name), "{name}");
    }
    for name in ["firefox", "gtk-common-themes", "core22", "code_beta"] {
        assert!(is_snap_name(name), "{name}");
    }
    for revision in [
        "",
        "0",
        "012",
        "x1",
        "-1",
        "1 ",
        "+1",
        "1234567890",
        "\u{661}",
    ] {
        assert_eq!(read_revision(revision), None, "{revision}");
    }
    assert_eq!(read_revision("5187"), Some(5187));
    let found = list_old_snaps(&[
        "tool  1  x1  latest/stable  someone  disabled",
        "tool  2  2  latest/stable  someone  -",
        "code  1  160  latest/stable  someone  disabled",
        "code  2  x2  latest/stable  someone  -",
    ]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_answer_in_another_form_is_not_an_empty_list() {
    for answer in [
        "Name  Version  Rev  Notes\nvlc  3.0  200  disabled\n",
        "error: cannot talk to snapd\n",
    ] {
        read_answer(Reading::OldSnapRevisions, answer.as_bytes()).unwrap_err();
    }
    read_answer(Reading::OldSnapRevisions, b"\xff").unwrap_err();
    read_answer(Reading::OldSnapRevisions, b"\n").unwrap_err();
}

#[test]
fn old_packages_are_the_files_that_the_program_names() {
    let answer = "==> Candidate packages:\n  \nzlib-1-1-x86_64.pkg.tar.zst\nzlib-1-1-x86_64.pkg.tar.zst.sig\n\n==> finished dry run: 1 candidates (disk space saved: 2 MiB)\n";
    let answer = read_answer(Reading::OldPackages, answer.as_bytes()).unwrap();
    assert_eq!(
        answer.going[0].compared,
        "zlib-1-1-x86_64.pkg.tar.zst\nzlib-1-1-x86_64.pkg.tar.zst.sig"
    );
    let none = b"==> no candidate packages found for pruning\n";
    assert_eq!(
        read_answer(Reading::OldPackages, none),
        Ok(Answer::default())
    );
}

#[test]
fn an_answer_that_is_cut_or_has_one_more_column_is_not_understood() {
    let active = "vlc  3.1  210  latest/stable  videolan**  -";
    for rest in [
        String::new(),
        "vlc  3.0  200  latest/stable  videolan**  disabled\nvlc  3.1  210\n".into(),
        format!("vlc  3.0  200  latest/stable  videolan**  disabled  more\n{active}\n"),
        format!("vlc  3.0  200  latest/stable  videolan**  disabled\n{active}"),
        format!("--purge  3.0  200  latest/stable  videolan**  disabled\n{active}\n"),
        format!("vlc  3.0  2x0  latest/stable  videolan**  disabled\n{active}\n"),
    ] {
        let title = if rest.is_empty() { "" } else { TITLE };
        let answer = format!("{title}{rest}");
        let read = read_answer(Reading::OldSnapRevisions, answer.as_bytes());
        assert!(read.is_err(), "{answer:?}: {read:?}");
    }
}

#[test]
fn an_unexpected_answer_about_packages_is_not_understood() {
    for answer in [
        "",
        "something else\n",
        "==> Candidate packages:\na-1-1-any.pkg.tar.zst\n",
        "==> Candidate packages:\na-1-1-any.pkg.tar.zst\n\n==> finished dry run: 2 candidates (disk space saved: 1 B)\n",
        "==> Candidate packages:\nnot a package\n\n==> finished dry run: 1 candidates (disk space saved: 1 B)\n",
        "==> no candidate packages found for pruning\nbut more\n",
    ] {
        let read = read_answer(Reading::OldPackages, answer.as_bytes());
        assert!(read.is_err(), "{answer:?}: {read:?}");
    }
}
