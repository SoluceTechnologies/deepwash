const START_OF_A_COMMENT: char = '#';
const CONTINUES_ON_THE_NEXT_LINE: char = '\\';
const CHAINS: [&str; 4] = ["account", "auth", "password", "session"];
const CONTROLS: [&str; 5] = ["binding", "optional", "required", "requisite", "sufficient"];
const INCLUDE: &str = "include";
const AUTHENTICATION: &str = "auth";
const TOUCH_ID_MODULE: &str = "pam_tid.so";
const RULE_OF_APPLE: [&str; 3] = [AUTHENTICATION, "sufficient", TOUCH_ID_MODULE];
const OTHER_RULES_OF_APPLE: [[&str; 3]; 2] = [
    [AUTHENTICATION, "sufficient", "pam_smartcard.so"],
    [AUTHENTICATION, "required", "pam_opendirectory.so"],
];

pub(super) fn find_line_that_is_not_understood(text: &str) -> Option<usize> {
    let mut lines = text.split('\n');
    lines
        .position(|line| !is_understood(read_active_part(line)))
        .map(|index| index + 1)
}

pub(super) fn find_touch_id_line(text: &str) -> Option<&str> {
    text.split('\n').find(|line| {
        let words = list_words(line);
        let module = words.get(2).copied().unwrap_or_default();
        let name = module.rsplit('/').next().unwrap_or_default();
        is_about_authentication(&words) && name.starts_with(TOUCH_ID_MODULE)
    })
}

pub(super) fn is_the_rule_of_apple(line: &str) -> bool {
    are_same(&list_words(line), &RULE_OF_APPLE)
}

pub(super) fn find_commented_rule_of_apple(text: &str) -> Option<&str> {
    text.split('\n').map(str::trim_end).find(|line| {
        let inside = line.strip_prefix(START_OF_A_COMMENT);
        inside.is_some_and(is_the_rule_of_apple)
    })
}

pub(super) fn includes(text: &str, policy: &str) -> bool {
    text.split('\n').any(|line| is_include_of(line, policy))
}

pub(super) fn has_other_rules_after(text: &str, policy: &str) -> bool {
    let after = text
        .split('\n')
        .skip_while(|line| !is_include_of(line, policy));
    after.skip(1).any(|line| {
        let words = list_words(line);
        let is_of_apple = OTHER_RULES_OF_APPLE
            .iter()
            .any(|rule| are_same(&words, rule));
        is_about_authentication(&words) && !is_of_apple
    })
}

fn is_include_of(line: &str, policy: &str) -> bool {
    are_same(&list_words(line), &[AUTHENTICATION, INCLUDE, policy])
}

fn is_about_authentication(words: &[&str]) -> bool {
    words.first().is_some_and(|word| is(AUTHENTICATION)(word))
}

fn are_same(words: &[&str], rule: &[&str; 3]) -> bool {
    matches!(words, [chain, control, name]
        if is(rule[0])(chain) && is(rule[1])(control) && *name == rule[2])
}

fn list_words(line: &str) -> Vec<&str> {
    read_active_part(line).split_ascii_whitespace().collect()
}

fn read_active_part(line: &str) -> &str {
    line.split(START_OF_A_COMMENT).next().unwrap_or_default()
}

fn is_understood(active: &str) -> bool {
    let is_plain = |letter: char| letter.is_ascii_graphic() || matches!(letter, ' ' | '\t' | '\r');
    if !active.chars().all(is_plain) || active.contains(CONTINUES_ON_THE_NEXT_LINE) {
        return false;
    }
    let words: Vec<&str> = active.split_ascii_whitespace().collect();
    match words.as_slice() {
        [] => true,
        [chain, control, rest @ ..] => {
            let is_known = |names: &[&str], word: &str| names.iter().any(|name| is(name)(word));
            let has_known_control = is_known(&CONTROLS, control) && !rest.is_empty();
            let includes_one = is(INCLUDE)(control) && rest.len() == 1;
            is_known(&CHAINS, chain) && (has_known_control || includes_one)
        }
        [_] => false,
    }
}

fn is(name: &str) -> impl Fn(&str) -> bool {
    move |word| word.eq_ignore_ascii_case(name)
}
