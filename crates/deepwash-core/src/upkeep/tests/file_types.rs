use super::computer::{TestComputer, assert_needed, assert_not_needed, assert_unknown};
use crate::upkeep::checks::linux::{desktop_entries, mime_types};

const MIME: &str = "home/lena/.local/share/mime";
const APPLICATIONS: &str = "home/lena/.local/share/applications";

fn add_types(computer: &TestComputer, changed: u64, written: Option<u64>) {
    computer.write(&format!("{MIME}/packages/acme.xml"), "<mime-info/>");
    computer.change_date(&format!("{MIME}/packages/acme.xml"), changed);
    computer.change_date(&format!("{MIME}/packages"), changed);
    if let Some(written) = written {
        computer.write(&format!("{MIME}/version"), "2.4\n");
        computer.change_date(&format!("{MIME}/version"), written);
    }
}

fn add_application(computer: &TestComputer, name: &str, lines: &str) {
    let content = format!("[Desktop Entry]\nType=Application\nName=Acme\n{lines}\n");
    computer.write(&format!("{APPLICATIONS}/{name}"), content);
}

fn write_cache(computer: &TestComputer, lines: &str) {
    let content = format!("[MIME Cache]\n{lines}");
    computer.write(&format!("{APPLICATIONS}/mimeinfo.cache"), content);
}

#[test]
fn types_older_than_their_files_need_nothing() {
    let computer = TestComputer::new();
    assert_not_needed(&computer.check(mime_types::check));
    add_types(&computer, 9, Some(3));
    assert_not_needed(&computer.check(mime_types::check));
}

#[test]
fn types_newer_than_their_files_or_never_written_are_needed() {
    for written in [Some(9), None] {
        let computer = TestComputer::new();
        add_types(&computer, 3, written);
        assert_needed(&computer.check(mime_types::check), &[]);
    }
}

#[test]
fn a_date_in_the_future_proves_nothing() {
    let mut computer = TestComputer::new();
    add_types(&computer, 3, Some(9));
    computer.now -= std::time::Duration::from_secs(5 * 86_400);
    assert_unknown(&computer.check(mime_types::check));
}

#[test]
fn an_application_that_is_missing_from_the_list_is_named() {
    let computer = TestComputer::new();
    add_application(&computer, "a.desktop", "MimeType=text/plain;image/png;");
    add_application(&computer, "below/b.desktop", "MimeType=text/plain;");
    write_cache(
        &computer,
        "image/png=a.desktop;\ntext/plain=a.desktop;below-b.desktop;\n",
    );
    assert_not_needed(&computer.check(desktop_entries::check));
    write_cache(&computer, "text/plain=a.desktop;below-b.desktop;\n");
    let answer = computer.check(desktop_entries::check);
    assert_needed(&answer, &["a.desktop"]);
}

#[test]
fn a_closed_folder_of_applications_makes_the_answer_unknown() {
    let computer = TestComputer::new();
    add_application(&computer, "below/a.desktop", "MimeType=text/plain;");
    let folder = format!("{APPLICATIONS}/below");
    if computer.close(&folder) {
        let answer = computer.check(desktop_entries::check);
        computer.open_again(&folder);
        assert_unknown(&answer);
    }
}

#[test]
fn applications_without_any_list_are_named() {
    let computer = TestComputer::new();
    add_application(&computer, "a.desktop", "MimeType=text/plain;");
    add_application(&computer, "b.desktop", "");
    let answer = computer.check(desktop_entries::check);
    assert_needed(&answer, &["a.desktop"]);
}

#[test]
fn what_the_list_leaves_out_by_rule_is_not_missing() {
    let computer = TestComputer::new();
    add_application(&computer, "a.desktop", "Hidden=true\nMimeType=text/plain;");
    add_application(
        &computer,
        "b.desktop",
        "MimeType=Plain;x/;foo/bar;TEXT/UP;text/a b; text/c;text/;",
    );
    add_application(&computer, "c.desktop", "MimeType=text/plain;\nno key here");
    computer.write(
        &format!("{APPLICATIONS}/d.desktop"),
        "MimeType=text/plain;\n[Desktop Entry]\nMimeType=text/plain;\n",
    );
    computer.link(&format!("{APPLICATIONS}/e.desktop"), "nowhere");
    add_application(
        &computer,
        "f.desktop",
        "Exec=a\n[Desktop Action new]\nMimeType=text/plain;",
    );
    assert_not_needed(&computer.check(desktop_entries::check));
}

#[test]
fn every_file_that_the_command_would_delete_is_named() {
    let namespace = "xmlns='http://www.freedesktop.org/standards/shared-mime-info'";
    let explain = |types: &str| format!("<mime-info {namespace}>{types}</mime-info>");
    let acme = "<mime-type type='application/x-acme'><comment>a &lt; b</comment></mime-type>";
    for (package, is_explained) in [
        (explain(acme), true),
        (explain("<mime-type type='Application/X-Acme'/>"), true),
        (
            format!("<?xml version='1.0'?>\n<!-- made up -->\n{}", explain(acme)),
            true,
        ),
        (explain(&format!("<!-- {acme} -->")), false),
        (explain(&format!("<other>{acme}</other>")), false),
        (explain("<mime-type type='application/x-other'/>"), false),
        (format!("<mime-info>{acme}</mime-info>"), false),
        (
            format!("<mime-info><mime-type {namespace} type='application/x-acme'/></mime-info>"),
            false,
        ),
        (format!("<mime-info {namespace}>{acme}"), false),
        (format!("{}<mime-info/>", explain(acme)), false),
        (format!("{} and more", explain(acme)), false),
        (explain(&format!("{acme}<comment>a & b</comment>")), false),
        (
            explain(&format!("{acme}<comment>&unknown;</comment>")),
            false,
        ),
        ("not xml".into(), false),
    ] {
        let computer = TestComputer::new();
        add_types(&computer, 3, None);
        computer.write(&format!("{MIME}/packages/acme.xml"), &package);
        computer.write(&format!("{MIME}/application/x-acme.xml"), "<mime-type/>");
        computer.write(&format!("{MIME}/application/notes.txt"), "mine");
        computer.write(&format!("{MIME}/elsewhere/mine.xml"), "mine");
        let answer = computer.check(mime_types::check);
        assert_needed(&answer, &[]);
        let expected: &[&str] = if is_explained {
            &[]
        } else {
            &["application/x-acme.xml"]
        };
        assert_eq!(answer.deletes, expected, "{package}");
    }
}

#[test]
fn a_folder_of_types_that_cannot_be_read_is_named_as_well() {
    let computer = TestComputer::new();
    add_types(&computer, 3, None);
    computer.write(&format!("{MIME}/image/mine.xml"), "mine");
    if !computer.close(&format!("{MIME}/image")) {
        return;
    }
    let answer = computer.check(mime_types::check);
    computer.open_again(&format!("{MIME}/image"));
    assert!(
        answer.deletes[0].contains("what 'image' holds"),
        "{answer:?}"
    );
}
