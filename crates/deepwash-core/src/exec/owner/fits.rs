pub(crate) fn fits_what_was_shown(
    shown: &str,
    now: &str,
    is_still_installed: &dyn Fn(&str) -> bool,
) -> bool {
    let shown: Vec<&str> = shown.lines().collect();
    let now: Vec<&str> = now.lines().collect();
    let mut missing = shown.iter().filter(|line| !now.contains(line));
    let has_gone = |line: &&str| {
        let name = line.split(' ').next().unwrap_or_default();
        !is_still_installed(name)
    };
    !now.is_empty()
        && now.first() == shown.first()
        && now.iter().all(|line| shown.contains(line))
        && missing.all(has_gone)
}
