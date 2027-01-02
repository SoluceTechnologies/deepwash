use crate::exec::owner::answer::{Going, read_answer};
use crate::exec::owner::row::{Reading, RemovalForm};
use crate::exec::owner::rpm_simulation::read_what_needs_them;

const APT_INTRODUCTION: &str = "Reading package lists...
Building dependency tree...
The following packages were automatically installed and are no longer required:
  libdraw1
Use 'sudo apt autoremove' to remove it.
The following packages will be REMOVED:
  draw draw-data
";

fn read(form: RemovalForm, answer: &str, wanted: &str) -> Result<Vec<Going>, &'static str> {
    let answer = read_answer(Reading::Removal(form), answer.as_bytes(), wanted)?;
    assert!(answer.left_alone.is_empty());
    Ok(answer.going)
}

fn read_apt(steps: &str, wanted: &str) -> Result<Vec<Going>, &'static str> {
    let answer = format!("{APT_INTRODUCTION}{steps}\n");
    read(RemovalForm::Apt, &answer, wanted)
}

fn read_dnf(packages: &str) -> Result<Vec<Going>, &'static str> {
    let answer = format!(r#"{{ "version": "1.0", "rpms": [{packages}] }}"#);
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
        r#"{ "nevra": "draw-0:2.1-1.fc43.x86_64", "action": "Remove", "reason": "User", "repo_id": "@System" },
        { "nevra": "lib-draw-3:1.0~rc1-3.fc43.noarch", "action": "Remove", "reason": "Dependency" }"#,
    );
    let going = going.unwrap().remove(0);
    assert_eq!(going.values, ["draw.x86_64", "lib-draw.noarch"]);
    assert_eq!(
        going.compared,
        "draw.x86_64 2.1-1.fc43\nlib-draw.noarch 3:1.0~rc1-3.fc43"
    );
}

#[test]
fn a_transaction_of_dnf_that_changes_more_or_has_another_form_is_refused() {
    let step = |nevra: &str, action: &str, reason: &str| {
        format!(r#"{{ "nevra": "{nevra}", "action": "{action}", "reason": "{reason}" }}"#)
    };
    let draw = step("draw-1-1.x86_64", "Remove", "User");
    assert!(read_dnf(&draw).is_ok());
    for rest in [
        format!("{draw}, {}", step("lib-1-1.x86_64", "Remove", "Clean")),
        format!("{draw}, {}", step("new-1-1.x86_64", "Install", "User")),
        format!("{draw}, {}", step("old-1-1.x86_64", "Replaced", "User")),
        format!(
            "{draw}, {}",
            step("old-1-1.x86_64", "Reason Change", "User")
        ),
        format!("{draw}, {}", step("--all", "Remove", "User")),
        format!("{draw}, {}", step("a b-1-1.x86_64", "Remove", "User")),
        format!("{draw}, {}", step("old-1-1 2.x86_64", "Remove", "User")),
        step("other-1-1.x86_64", "Remove", "User"),
        r#"{ "action": "Remove" }"#.into(),
    ] {
        assert!(read_dnf(&rest).is_err(), "{rest}");
    }
    for answer in [
        format!(r#"{{ "version": "2.0", "rpms": [{draw}] }}"#),
        format!(r#"{{ "rpms": [{draw}] }}"#),
        format!(r#"{{ "version": "1.0", "rpms": [{draw}], "groups": [{{}}] }}"#),
        format!(r#"{{ "version": "1.0", "rpms": [{draw}], "surprise": 1 }}"#),
        format!(r#"{{ "version": "1.0", "rpms": [{draw}"#),
        r#"{ "version": "1.0" }"#.into(),
        String::new(),
    ] {
        assert!(
            read(RemovalForm::Dnf, &answer, "draw.x86_64").is_err(),
            "{answer}"
        );
    }
}

#[test]
fn rpm_names_what_still_needs_the_packages() {
    let answer = "error: Failed dependencies:
\tdraw is needed by (installed) zoom-draw-1:1.0-3.noarch
\tlibdraw.so.1()(64bit) is needed by (installed) paint-2-1.fc43.x86_64
";
    let needing = read_what_needs_them(answer).unwrap();
    assert_eq!(needing, ["zoom-draw.noarch", "paint.x86_64"]);
    for answer in [
        "error: package draw is not installed\n",
        "error: Failed dependencies:\n\tdraw conflicts with paint-2-1.x86_64\n",
        "error: Failed dependencies:\n\tdraw is needed by paint-2-1.x86_64\n",
        "warning: something\nerror: Failed dependencies:\n",
        "",
    ] {
        assert_eq!(read_what_needs_them(answer), None, "{answer}");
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
