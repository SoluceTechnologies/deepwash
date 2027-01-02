use crate::exec::owner::answer::{Going, read_answer};
use crate::exec::owner::row::{Reading, RemovalForm};

const APT_INTRODUCTION: &str = "Reading package lists...
Building dependency tree...
The following packages were automatically installed and are no longer required:
  libdraw1
Use 'sudo apt autoremove' to remove it.
The following packages will be REMOVED:
  draw draw-data
";
const DNF_TITLES: &str = "Package  Arch  Version  Repository  Size\n";

fn read(form: RemovalForm, answer: &str, wanted: &str) -> Result<Vec<Going>, &'static str> {
    read_answer(Reading::Removal(form), answer.as_bytes(), wanted)
}

fn read_apt(steps: &str, wanted: &str) -> Result<Vec<Going>, &'static str> {
    let answer = format!("{APT_INTRODUCTION}{steps}\n");
    read(RemovalForm::Apt, &answer, wanted)
}

fn read_dnf(rest: &str) -> Result<Vec<Going>, &'static str> {
    let answer = format!("{DNF_TITLES}{rest}\n");
    read(RemovalForm::Dnf, &answer, "draw.x86_64")
}

fn read_zypper(summary: &str) -> Result<Vec<Going>, &'static str> {
    let answer = format!(
        "<?xml version='1.0'?>\n<stream>\n<message type=\"info\">Resolving</message>\n{summary}\n</stream>\n"
    );
    read(RemovalForm::Zypper, &answer, "draw.x86_64")
}

#[test]
fn apt_names_every_package_that_goes() {
    let going = read_apt(
        "0 upgraded, 0 newly installed, 3 to remove and 7 not upgraded.
Remv zoom-draw [3:1.0~rc1+dfsg-2ubuntu1]
Remv draw [2.1-1] [draw-data:amd64 zoom-draw:amd64 ]
Remv draw-data:i386 [2.1-1] []",
        "draw:native",
    );
    let going = going.unwrap().remove(0);
    assert_eq!(going.values, ["draw:native", "draw-data:i386", "zoom-draw"]);
    assert_eq!(
        going.told,
        [
            "draw 2.1-1",
            "draw-data:i386 2.1-1",
            "zoom-draw 3:1.0~rc1+dfsg-2ubuntu1"
        ]
    );
    let nothing = "0 upgraded, 0 newly installed, 0 to remove and 7 not upgraded.";
    assert_eq!(read_apt(nothing, "draw:native"), Ok(Vec::new()));
}

#[test]
fn a_short_name_is_the_wanted_package_of_this_computer_only() {
    let steps = "0 upgraded, 0 newly installed, 1 to remove and 0 not upgraded.\nRemv draw [1]";
    let own = if cfg!(target_arch = "aarch64") {
        "draw:arm64"
    } else {
        "draw:amd64"
    };
    for (wanted, is_it) in [("draw:native", true), (own, true), ("draw:i386", false)] {
        assert_eq!(read_apt(steps, wanted).is_ok(), is_it, "{wanted}");
    }
    let foreign = steps.replace("draw", "draw:i386");
    assert!(read_apt(&foreign, "draw:i386").is_ok());
    assert!(read_apt(&foreign, "draw:native").is_err());
}

#[test]
fn an_answer_of_apt_that_changes_more_or_has_another_form_is_refused() {
    let removes = "0 upgraded, 0 newly installed, 1 to remove and 0 not upgraded.";
    for steps in [
        "0 upgraded, 3 newly installed, 1 to remove and 3 not upgraded.\nRemv draw [1]".into(),
        "1 upgraded, 0 newly installed, 1 to remove and 3 not upgraded.\nRemv draw [1]".into(),
        "0 upgraded, 0 newly installed, 1 downgraded, 1 to remove and 3 not upgraded.\nRemv draw [1]".into(),
        format!("{removes}\nRemv draw [1]\nInst draw:i386 (1 Made-up [i386])"),
        format!("{removes}\nRemv draw [1]\nConf other (1 Made-up [amd64])"),
        format!("{removes}\nPurg draw [1]"),
        format!("{removes}\n1 not fully installed or removed.\nRemv draw [1]"),
        format!("{removes}\nRemv draw [1]\nRemv other [1]"),
        format!("{removes}\nRemv draw"),
        format!("{removes}\nRemv draw []"),
        format!("{removes}\nRemv draw [1] and more"),
        format!("{removes}\nRemv --draw [1]"),
        format!("{removes}\nRemv other [1]"),
        format!("{removes}\nsomething new"),
        "Remv draw [1]".into(),
    ] {
        assert!(read_apt(&steps, "draw:native").is_err(), "{steps}");
    }
}

#[test]
fn dnf_names_every_package_that_goes() {
    let going = read_dnf(
        "Removing:
 draw         x86_64  2.1-1.fc43   made-up  12.0 MiB
Removing dependent packages:
 zoom-draw    noarch  0:1.0-3.fc43 @System   1.0 KiB

Transaction Summary:
 Removing:           2 packages

After this operation, 12 MiB will be freed (install 0 B, remove 12 MiB).",
    );
    let going = going.unwrap().remove(0);
    assert_eq!(going.values, ["draw.x86_64", "zoom-draw.noarch"]);
    assert_eq!(
        going.compared,
        "draw.x86_64 2.1-1.fc43\nzoom-draw.noarch 0:1.0-3.fc43"
    );
    let nothing = "No packages to remove for argument: draw\n\nNothing to do.\n";
    assert_eq!(
        read(RemovalForm::Dnf, nothing, "draw.x86_64"),
        Ok(Vec::new())
    );
}

#[test]
fn an_answer_of_dnf_that_changes_more_or_has_another_form_is_refused() {
    let row = "Removing:\n draw x86_64 1-1 made-up 1 MiB\n";
    let one = "\nTransaction Summary:\n Removing: 1 package\n";
    assert!(read_dnf(&format!("{row}{one}")).is_ok());
    for rest in [
        format!(
            "{row}Removing unused dependencies:\n lib x86_64 1-1 made-up 1 MiB\n\nTransaction Summary:\n Removing: 2 packages\n"
        ),
        format!("{row}Installing:\n other x86_64 1-1 made-up 1 MiB\n{one}"),
        format!("{row}Changing reason:\n other x86_64 1-1 made-up 1 MiB\n{one}"),
        format!("{row}\nTransaction Summary:\n Removing: 1 package\n Installing: 1 package\n"),
        format!("{row}\nTransaction Summary:\n Removing: 2 packages\n"),
        row.to_string(),
        format!("draw x86_64 1-1 made-up 1 MiB\n{one}"),
        format!("Removing:\n other x86_64 1-1 made-up 1 MiB\n{one}"),
        format!("Removing:\n draw x86_64\n{one}"),
    ] {
        assert!(read_dnf(&rest).is_err(), "{rest}");
    }
}

#[test]
fn zypper_names_every_package_that_goes() {
    let going = read_zypper(
        "<install-summary download-size=\"0\" space-usage-diff=\"-1200\" packages-to-change=\"2\">
<to-remove>
<solvable type=\"package\" name=\"draw\" edition=\"2.1-1.1\" arch=\"x86_64\" summary=\"Draw &lt;things&gt; = &quot;now&quot;\"/>
<solvable type=\"package\" name=\"zoom-draw\" edition=\"1.0-3\" arch=\"noarch\"><description>More &amp; more</description>
</solvable>
</to-remove>
</install-summary>",
    );
    let going = going.unwrap().remove(0);
    assert_eq!(going.values, ["draw.x86_64", "zoom-draw.noarch"]);
    assert_eq!(
        going.told,
        ["draw.x86_64 2.1-1.1", "zoom-draw.noarch 1.0-3"]
    );
}

#[test]
fn an_answer_of_zypper_that_changes_more_or_has_another_form_is_refused() {
    let entry = |kind: &str| {
        format!("<solvable type=\"{kind}\" name=\"draw\" edition=\"1-1\" arch=\"x86_64\"/>")
    };
    let wrap = |count: u32, inside: &str| {
        format!("<install-summary packages-to-change=\"{count}\">{inside}</install-summary>")
    };
    let removes = format!("<to-remove>{}</to-remove>", entry("package"));
    assert!(read_zypper(&wrap(1, &removes)).is_ok());
    let whole = wrap(1, &removes);
    for summary in [
        wrap(
            2,
            &format!("{removes}<to-install>{}</to-install>", entry("package")),
        ),
        wrap(
            1,
            &format!("<to-change-arch>{}</to-change-arch>", entry("package")),
        ),
        wrap(1, &format!("<to-remove>{}</to-remove>", entry("pattern"))),
        wrap(2, &removes),
        wrap(1, "<surprise/>"),
        format!("{whole}{whole}"),
        whole.replace("</install-summary>", ""),
        whole.replace("arch=\"x86_64\"", ""),
        whole.replace("name=\"draw\"", "name=\"draw\" name=\"other\""),
        "<message type=\"error\">Broken</message>".into(),
    ] {
        assert!(read_zypper(&summary).is_err(), "{summary}");
    }
}

#[test]
fn pacman_names_the_package_that_goes_and_nothing_else_is_read() {
    let read_pacman = |answer| read(RemovalForm::Pacman, answer, "draw");
    let going = read_pacman("draw 2:1.0-3\n").unwrap();
    assert_eq!(going[0].values, ["draw"]);
    for answer in [
        "draw 1.0-3",
        "draw\n",
        "other 1.0-3\n",
        ":: draw is designated as a HoldPkg.\ndraw 1.0-3\n",
        "draw 1.0-3\n\n",
    ] {
        assert!(read_pacman(answer).is_err(), "{answer}");
    }
}
