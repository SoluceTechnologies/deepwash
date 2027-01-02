const RESTART_NEEDED: [i32; 2] = [3010, 1641];
const ANOTHER_ONE_IS_RUNNING: i32 = 1618;
const UNKNOWN_PRODUCT: i32 = 1605;

pub(in crate::exec::owner) fn asks_for_a_restart(code: i32) -> bool {
    RESTART_NEEDED.contains(&code)
}

pub(in crate::exec::owner) fn explain_what_touched_nothing(code: i32) -> Option<&'static str> {
    match code {
        ANOTHER_ONE_IS_RUNNING => Some(
            "Windows Installer is busy with another application, so nothing was removed. Try again when it has ended",
        ),
        UNKNOWN_PRODUCT => Some(
            "Windows Installer does not know this product for this account, so nothing was removed",
        ),
        _ => None,
    }
}
