use super::Source;
use crate::safety::is_of_macos;

const LONGEST_NAME: usize = 255;
const LENGTHS_IN_A_PRODUCT_CODE: [usize; 5] = [8, 4, 4, 4, 12];
const LENGTH_OF_A_PUBLISHER_CODE: usize = 13;

pub(super) fn is_debian_package(name: &str) -> bool {
    let (package, architecture) = name.split_once(':').unwrap_or((name, "all"));
    is_made_of(package, "+-.")
        && !package.contains(|letter: char| letter.is_ascii_uppercase())
        && is_made_of(architecture, "-")
}

pub(super) fn is_rpm_package(name: &str) -> bool {
    is_made_of(name, "+-._")
}

pub(super) fn is_pacman_package(name: &str) -> bool {
    is_made_of(name, "@._+-")
}

pub(super) fn is_snap(name: &str) -> bool {
    let (snap, instance) = name.split_once('_').unwrap_or((name, "a"));
    is_made_of(snap, "-") && is_made_of(instance, "")
}

pub(super) fn is_flatpak(identifier: &str) -> bool {
    let mut parts = identifier.split('.');
    parts.clone().count() >= 3
        && is_made_of(identifier, ".-_")
        && parts.all(|part| !part.is_empty())
}

pub(super) fn is_flatpak_reference(reference: &str) -> bool {
    let parts: Vec<&str> = reference.split('/').collect();
    matches!(parts[..], [identifier, architecture, branch]
        if is_flatpak(identifier) && is_made_of(architecture, "_-") && is_made_of(branch, "._-"))
}

pub(super) fn is_cask(token: &str) -> bool {
    is_made_of(token, "@-._+") && !token.contains(|letter: char| letter.is_ascii_uppercase())
}

pub(super) fn is_bundle_identifier(identifier: &str) -> bool {
    let mut parts = identifier.split('.');
    parts.clone().count() >= 2
        && is_made_of(identifier, ".-_")
        && parts.all(|part| !part.is_empty())
}

pub(crate) fn is_product_code(name: &str) -> bool {
    let inside = name
        .strip_prefix('{')
        .and_then(|name| name.strip_suffix('}'));
    inside.is_some_and(|code| {
        let parts: Vec<&str> = code.split('-').collect();
        let is_hexadecimal = |part: &&str| part.bytes().all(|byte| byte.is_ascii_hexdigit());
        let lengths = parts.iter().map(|part| part.len());
        lengths.eq(LENGTHS_IN_A_PRODUCT_CODE) && parts.iter().all(is_hexadecimal)
    })
}

pub(super) fn is_store_family(name: &str) -> bool {
    name.rsplit_once('_').is_some_and(|(package, publisher)| {
        is_made_of(package, ".-")
            && publisher.len() == LENGTH_OF_A_PUBLISHER_CODE
            && has_only(publisher, "")
    })
}

pub(crate) fn is_store_package(full_name: &str) -> bool {
    is_made_of(full_name, "._-~")
}

pub(crate) fn is_service_label(label: &str) -> bool {
    is_made_of(label, ".-_") && !is_of_macos(label)
}

pub(crate) fn is_package_name(source: Source, name: &str) -> bool {
    match source {
        Source::Apt => is_debian_package(name),
        Source::Dnf | Source::Zypper => is_rpm_package(name),
        Source::Pacman => is_pacman_package(name),
        Source::Snap => is_snap(name),
        Source::Flatpak { .. } => is_flatpak_reference(name),
        Source::Cask => is_cask(name),
        Source::AppImage
        | Source::DesktopEntry
        | Source::Bundle
        | Source::Registered
        | Source::Store => false,
    }
}

pub(crate) fn leave_out_architecture(source: Source, package: &str) -> &str {
    let parts = match source {
        Source::Apt => package.split_once(':'),
        Source::Dnf | Source::Zypper => package.rsplit_once('.'),
        _ => None,
    };
    parts.map_or(package, |(name, _)| name)
}

fn is_made_of(name: &str, marks: &str) -> bool {
    name.len() <= LONGEST_NAME
        && name.starts_with(|letter: char| letter.is_ascii_alphanumeric() || letter == '_')
        && has_only(name, marks)
}

fn has_only(name: &str, marks: &str) -> bool {
    name.chars()
        .all(|letter| letter.is_ascii_alphanumeric() || marks.contains(letter))
}
