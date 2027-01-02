pub(super) const OWN_LINE: &str =
    "auth       sufficient     pam_tid.so     # written by 'deepwash touchid enable'";

pub(super) fn holds_own_line(text: &str) -> bool {
    text.split('\n').any(is_own_line)
}

pub(super) fn add_own_line(text: &str) -> String {
    if text.is_empty() || text.ends_with('\n') {
        format!("{text}{OWN_LINE}\n")
    } else {
        format!("{text}\n{OWN_LINE}")
    }
}

pub(super) fn take_own_line_out(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if !is_own_line(line.trim_end_matches('\n')) {
            kept.push_str(line);
        } else if !line.ends_with('\n') && kept.ends_with('\n') {
            kept.pop();
        }
    }
    kept
}

fn is_own_line(line: &str) -> bool {
    line == OWN_LINE
}
