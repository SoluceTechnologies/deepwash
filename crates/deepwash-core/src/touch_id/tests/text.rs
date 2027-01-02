use crate::touch_id::words::{
    find_commented_rule_of_apple, find_line_that_is_not_understood, find_touch_id_line,
    has_other_rules_after, includes, is_the_rule_of_apple,
};

pub const SUDO: &str = "# sudo: auth account password session
auth       include        sudo_local
auth       sufficient     pam_smartcard.so
auth       required       pam_opendirectory.so
account    required       pam_permit.so
password   required       pam_deny.so
session    required       pam_permit.so
";
pub const TEMPLATE: &str =
    "# sudo_local: local config file which survives system update and is included for sudo
# uncomment following line to enable Touch ID for sudo
#auth       sufficient     pam_tid.so
";

#[test]
fn a_commented_line_does_not_count() {
    for off in [
        TEMPLATE,
        "auth sufficient # pam_tid.so",
        "account sufficient pam_tid.so",
    ] {
        assert_eq!(find_touch_id_line(off), None, "{off}");
    }
    for (line, is_of_apple) in [
        ("auth sufficient pam_tid.so", true),
        ("auth\tsufficient  pam_tid.so # mine", true),
        ("  AUTH\trequired  /usr/lib/pam/pam_tid.so.2 # mine", false),
        ("auth sufficient pam_tid.so ignore_ssh", false),
    ] {
        let text = format!("# first\n{line}\n");
        assert_eq!(find_touch_id_line(&text), Some(line));
        assert_eq!(is_the_rule_of_apple(line), is_of_apple, "{line}");
    }
}

#[test]
fn the_line_to_uncomment_is_the_one_of_apple() {
    let line = "#auth       sufficient     pam_tid.so";
    assert_eq!(find_commented_rule_of_apple(TEMPLATE), Some(line));
    for other in [&TEMPLATE[..100], "##auth sufficient pam_tid.so", &line[1..]] {
        assert_eq!(find_commented_rule_of_apple(other), None, "{other}");
    }
}

#[test]
fn only_a_sudo_that_reads_the_local_file_offers_it() {
    assert!(includes(SUDO, "sudo_local"));
    for without in [
        "#auth include sudo_local",
        "auth sufficient pam_smartcard.so",
        "account include sudo_local",
        "auth include sudo_local_old",
    ] {
        assert!(!includes(without, "sudo_local"), "{without}");
    }
}

#[test]
fn a_rule_that_apple_did_not_write_is_seen_after_the_include_only() {
    assert!(!has_other_rules_after(SUDO, "sudo_local"));
    let second_factor = "auth required pam_second_factor.so";
    let after = format!("{SUDO}{second_factor}\n");
    assert!(has_other_rules_after(&after, "sudo_local"));
    let before = format!("{second_factor}\n{SUDO}");
    assert!(!has_other_rules_after(&before, "sudo_local"));
    let changed = SUDO.replace("required       pam_open", "sufficient pam_open");
    assert!(has_other_rules_after(&changed, "sudo_local"));
}

#[test]
fn a_line_that_pam_refuses_is_found() {
    for understood in [
        "",
        "\n\n",
        TEMPLATE,
        SUDO,
        "auth optional a.so",
        "# a \\\nauth required a.so # \\",
    ] {
        assert_eq!(find_line_that_is_not_understood(understood), None);
    }
    for broken in [
        "auth",
        "auth sufficient",
        "auth sufficient # pam_tid.so",
        "auth sufficent pam_tid.so",
        "auth include",
        "auth include a b",
        "auth optional other.so \\",
        "auth optional other.so \\ # goes on",
        "auth optional other.so\0",
        "auth optional caf\u{e9}.so",
        "auth\u{a0}optional other.so",
    ] {
        let text = format!("# first\n{broken}\n");
        assert_eq!(find_line_that_is_not_understood(&text), Some(2), "{broken}");
    }
}
