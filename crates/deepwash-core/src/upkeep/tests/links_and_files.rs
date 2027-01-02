use super::computer::{TestComputer, assert_needed, assert_not_needed, assert_unknown};
use crate::upkeep::checks::linux::{command_links, configuration_files};

#[test]
fn only_a_link_that_leads_to_nothing_is_named() {
    let computer = TestComputer::new();
    computer.write("usr/local/bin/acme-tool", "");
    computer.link("usr/local/bin/good", "acme-tool");
    assert_not_needed(&computer.check(command_links::check));
    computer.link("usr/local/bin/gone", "../acme/old/run");
    computer.link("home/lena/.local/bin/first", "second");
    computer.link("home/lena/.local/bin/second", "nowhere");
    let names = [
        "{root}/home/lena/.local/bin/first",
        "{root}/home/lena/.local/bin/second",
        "{root}/usr/local/bin/gone",
    ]
    .map(|name| computer.fill(name));
    let names = names.each_ref().map(String::as_str);
    assert_needed(&computer.check(command_links::check), &names);
}

#[test]
fn a_link_to_a_server_or_to_another_disk_is_not_judged() {
    let mut computer = TestComputer::new();
    computer.mount_a_server("srv/team");
    computer.link("usr/local/bin/a", computer.root.join("srv/team/a"));
    assert_unknown(&computer.check(command_links::check));
    let computer = TestComputer::new();
    computer.link("usr/local/bin/a", computer.root.join("media/disk/a"));
    assert_unknown(&computer.check(command_links::check));
}

#[test]
fn only_new_versions_that_wait_are_named() {
    let computer = TestComputer::new();
    for name in [
        "etc/acme.conf",
        "etc/acme.conf.dpkg-old",
        "etc/acme.conf.pacsave",
        "etc/acme.conf.rpmsave",
        "etc/.pacnew",
        "etc/acme.conf.dpkg-dist.txt",
    ] {
        computer.write(name, "");
    }
    computer.make_folder("etc/folder.pacnew");
    assert_not_needed(&computer.check(configuration_files::check));
    let names = ["a.dpkg-dist", "b.ucf-dist", "c.rpmnew", "d.pacnew"];
    let names = names.map(|name| computer.write(&format!("etc/acme/{name}"), ""));
    let names = names.each_ref().map(|name| name.to_str().unwrap());
    assert_needed(&computer.check(configuration_files::check), &names);
}

#[test]
fn a_link_is_not_followed_out_of_the_folder() {
    let computer = TestComputer::new();
    computer.write("srv/acme/a.pacnew", "");
    computer.link("etc/acme", computer.root.join("srv/acme"));
    computer.link("etc/loop", computer.root.join("etc"));
    assert_not_needed(&computer.check(configuration_files::check));
}

#[test]
fn a_folder_that_is_closed_makes_the_answer_unknown() {
    let computer = TestComputer::new();
    computer.write("etc/closed/a.conf", "");
    if !computer.close("etc/closed") {
        println!("NOT RUN: this account reads every folder");
        return;
    }
    let answer = computer.check(configuration_files::check);
    computer.open_again("etc/closed");
    assert_unknown(&answer);
    assert!(answer.details[0].contains("/etc/closed"), "{answer:?}");
}
