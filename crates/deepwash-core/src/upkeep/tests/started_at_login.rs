use super::computer::{TestComputer, assert_needed, assert_not_needed, assert_unknown};
use crate::upkeep::checks::linux::autostart::check;

const OWN: &str = "home/lena/.config/autostart";
const SHARED: &str = "etc/xdg/autostart";

fn add_entry(computer: &TestComputer, folder: &str, name: &str, lines: &str) {
    let lines = computer.fill(lines);
    let content = format!("[Desktop Entry]\nType=Application\nName=Acme\n{lines}\n");
    computer.write(&format!("{folder}/{name}"), content);
}

#[test]
fn a_program_that_is_gone_is_named_and_one_that_is_there_is_not() {
    let mut computer = TestComputer::new();
    let tool = computer.write("usr/bin/acme-tool", "");
    computer.set_variable("PATH", tool.parent().unwrap().to_str().unwrap());
    add_entry(
        &computer,
        OWN,
        "gone.desktop",
        "Exec=\"{root}/opt/acme tool/run\" --quiet",
    );
    add_entry(
        &computer,
        OWN,
        "here.desktop",
        "Exec={root}/usr/bin/acme-tool",
    );
    add_entry(&computer, SHARED, "by-name.desktop", "Exec=acme-tool --now");
    let gone = computer.fill("gone.desktop: {root}/opt/acme tool/run");
    assert_needed(&computer.check(check), &[&gone]);
}

#[test]
fn an_entry_that_never_starts_is_left_alone() {
    let mut computer = TestComputer::new();
    computer.set_variable("XDG_CURRENT_DESKTOP", "Acme:GNOME");
    for (number, lines) in [
        "Hidden=true",
        "X-GNOME-Autostart-enabled=false",
        "TryExec={root}/opt/gone",
        "OnlyShowIn=KDE;XFCE;",
        "NotShowIn=GNOME;",
    ]
    .iter()
    .enumerate()
    {
        let lines = format!("Exec={{root}}/opt/gone\n{lines}");
        add_entry(&computer, OWN, &format!("{number}.desktop"), &lines);
    }
    assert_not_needed(&computer.check(check));
}

#[test]
fn an_entry_of_the_user_hides_the_one_of_the_system() {
    let computer = TestComputer::new();
    add_entry(&computer, SHARED, "a.desktop", "Exec={root}/opt/gone");
    add_entry(&computer, OWN, "a.desktop", "Hidden=true");
    assert_not_needed(&computer.check(check));
}

#[test]
fn what_cannot_be_told_is_unknown_and_never_needed() {
    for lines in [
        "Exec=acme-that-is-nowhere",
        "Exec={root}/media/lena/disk/acme",
        "Exec={root}/srv/team/acme",
        "Exec={root}/opt/gone\nOnlyShowIn=KDE;",
    ] {
        let mut computer = TestComputer::new();
        computer.mount_a_server("srv/team");
        add_entry(&computer, OWN, "a.desktop", lines);
        assert_unknown(&computer.check(check));
    }
}
