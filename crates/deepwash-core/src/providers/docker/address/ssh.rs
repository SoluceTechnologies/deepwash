use super::tcp::{is_server_name, split_port};

pub fn read(server: &str) -> Option<String> {
    let server = server.strip_suffix('/').unwrap_or(server);
    let (user, place) = match server.split_once('@') {
        Some((user, place)) => (Some(user), place),
        None => (None, server),
    };
    let (name, port) = split_port(place)?;
    let has_usable_port = !place.ends_with(':') && (port.is_empty() || port.parse::<u16>().is_ok());
    let is_usable = user.is_none_or(is_user_name) && is_server_name(name) && has_usable_port;
    is_usable.then(|| server.into())
}

fn is_user_name(user: &str) -> bool {
    let is_accepted = |character: char| {
        character.is_ascii_alphanumeric() || matches!(character, '-' | '.' | '_' | '+')
    };
    !user.is_empty() && !user.starts_with('-') && user.chars().all(is_accepted)
}
