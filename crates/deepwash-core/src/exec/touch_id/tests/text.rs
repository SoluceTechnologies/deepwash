use crate::exec::touch_id::policy::{OWN_LINE, add_own_line, holds_own_line, take_own_line_out};
use crate::exec::touch_id::words::{
    asks_touch_id, find_line_that_is_not_understood, includes, mentions_touch_id,
};

const SUDO: &str = "# sudo: auth account password session
auth       include        sudo_local
auth       sufficient     pam_smartcard.so
auth       required       pam_opendirectory.so
account    required       pam_permit.so
password   required       pam_deny.so
session    required       pam_permit.so
";
const TEMPLATE: &str =
    "# sudo_local: local config file which survives system update and is included for sudo
# uncomment following line to enable Touch ID for sudo
#auth       sufficient     pam_tid.so
";
const TEXTS: [&str; 9] = [
    "",
    "\n",
    "\n\n",
    TEMPLATE,
    SUDO,
    "auth optional pam_reattach.so",
    "auth optional pam_reattach.so\n\n# end",
    "# caf\u{e9}\r\nauth\toptional\tother.so\r\n",
    "   ",
];

#[test]
fn the_other_lines_stay_byte_for_byte() {
    for text in TEXTS {
        let on = add_own_line(text);
        assert!(on.starts_with(text), "{text:?}");
        let added = on[text.len()..].trim_matches('\n');
        assert_eq!(added, OWN_LINE, "{text:?}");
        assert_eq!(take_own_line_out(&on), text, "{text:?}");
    }
}

#[test]
fn a_line_added_after_ours_stays() {
    let on = format!("first\n{OWN_LINE}\nsecond");
    assert_eq!(take_own_line_out(&on), "first\nsecond");
}

#[test]
fn our_line_is_read_by_pam_as_the_one_of_apple() {
    let active = OWN_LINE.split('#').next().unwrap();
    let words: Vec<&str> = active.split_ascii_whitespace().collect();
    assert_eq!(words, ["auth", "sufficient", "pam_tid.so"]);
    let of_apple = TEMPLATE.lines().last().unwrap().trim_start_matches('#');
    assert_eq!(active.trim_end(), of_apple);
}

#[test]
fn a_commented_line_does_not_count() {
    assert!(!asks_touch_id(TEMPLATE) && mentions_touch_id(TEMPLATE));
    assert!(!asks_touch_id("auth sufficient # pam_tid.so"));
    assert!(!asks_touch_id("account sufficient pam_tid.so"));
    for on in [
        "auth sufficient pam_tid.so",
        "  AUTH\trequired  /usr/lib/pam/pam_tid.so.2 # mine",
        "# first\nauth sufficient pam_tid.so",
    ] {
        assert!(asks_touch_id(on), "{on}");
        assert!(!holds_own_line(on), "{on}");
    }
}

#[test]
fn a_commented_copy_of_our_line_is_not_ours() {
    let commented = format!("#{OWN_LINE}\n");
    assert!(!holds_own_line(&commented));
    assert_eq!(take_own_line_out(&commented), commented);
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
fn a_line_that_would_make_pam_refuse_everything_is_found() {
    for understood in TEXTS {
        assert_eq!(find_line_that_is_not_understood(understood), None);
        let on = add_own_line(understood);
        assert_eq!(find_line_that_is_not_understood(&on), None, "{on}");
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

#[test]
fn a_comment_may_hold_anything() {
    let text = "# a \\\n#\u{1b}[31m\nauth required a.so # \\";
    assert_eq!(find_line_that_is_not_understood(text), None);
}
