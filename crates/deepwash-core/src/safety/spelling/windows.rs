use super::starts_with_drive;

const VERBATIM_PREFIX: &str = r"\\?\";
const DEVICE_PREFIX: &str = r"\\.\";
const VERBATIM_SHARE: &str = r"unc\";
const DRIVE_LENGTH: usize = r"C:\".len();
const DEVICE_NAMES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];
const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];
const DEVICE_NUMBERS: [char; 12] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³'];
const FORBIDDEN_CHARACTERS: [char; 6] = ['<', '>', '"', '|', '?', '*'];

pub(super) fn find_windows_problem(text: &str) -> Option<&'static str> {
    let Some(names) = leave_prefix(text) else {
        return Some("starts with the name of a device or a volume");
    };
    names
        .split('\\')
        .filter(|name| !name.is_empty() && *name != ".")
        .find_map(find_name_problem)
}

fn leave_prefix(text: &str) -> Option<String> {
    let path = text.replace('/', r"\").to_lowercase();
    if path.starts_with(DEVICE_PREFIX) {
        return None;
    }
    let Some(verbatim_path) = path.strip_prefix(VERBATIM_PREFIX) else {
        return Some(leave_drive(&path).unwrap_or(&path).to_string());
    };
    if text.contains('/') {
        return None;
    }
    match verbatim_path.strip_prefix(VERBATIM_SHARE) {
        Some(share) if share.starts_with(r".\") => None,
        Some(share) => Some(share.to_string()),
        None => leave_drive(verbatim_path).map(str::to_string),
    }
}

fn leave_drive(path: &str) -> Option<&str> {
    starts_with_drive(path).then(|| &path[DRIVE_LENGTH..])
}

fn find_name_problem(name: &str) -> Option<&'static str> {
    if name.contains(':') {
        Some("contains a colon after the drive letter")
    } else if name.ends_with(['.', ' ']) {
        Some("has a name ending with a dot or a space")
    } else if name.contains(FORBIDDEN_CHARACTERS) {
        Some("contains a character that names cannot hold")
    } else if is_device_name(name) {
        Some("contains the name of a device")
    } else {
        None
    }
}

fn is_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    DEVICE_NAMES.contains(&stem)
        || NUMBERED_DEVICES.iter().any(|device| {
            stem.strip_prefix(device).is_some_and(|number| {
                DEVICE_NUMBERS
                    .iter()
                    .any(|digit| number == digit.to_string())
            })
        })
}
