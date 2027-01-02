const START_OF_A_COMMENT: char = '#';
const CONTINUES_ON_THE_NEXT_LINE: char = '\\';
const CHAINS: [&str; 4] = ["account", "auth", "password", "session"];
const CONTROLS: [&str; 5] = ["binding", "optional", "required", "requisite", "sufficient"];
const INCLUDE: &str = "include";
const AUTHENTICATION: &str = "auth";
const TOUCH_ID_MODULE: &str = "pam_tid.so";

pub(super) fn find_line_that_is_not_understood(text: &str) -> Option<usize> {
    let mut lines = text.split('\n');
    lines
        .position(|line| !is_understood(read_active_part(line)))
        .map(|index| index + 1)
}

pub(super) fn asks_touch_id(text: &str) -> bool {
    text.split('\n').any(|line| {
        let mut words = read_active_part(line).split_ascii_whitespace();
        let is_authentication = words.next().is_some_and(is(AUTHENTICATION));
        let module = words.nth(1).unwrap_or_default();
        let name = module.rsplit('/').next().unwrap_or_default();
        is_authentication && name.starts_with(TOUCH_ID_MODULE)
    })
}

pub(super) fn includes(text: &str, policy: &str) -> bool {
    text.split('\n').any(|line| {
        let words = read_active_part(line).split_ascii_whitespace();
        let words: Vec<&str> = words.collect();
        matches!(words.as_slice(), [chain, control, name]
            if is(AUTHENTICATION)(chain) && is(INCLUDE)(control) && *name == policy)
    })
}

pub(super) fn mentions_touch_id(text: &str) -> bool {
    text.contains(TOUCH_ID_MODULE)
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
