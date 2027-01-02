use std::net::Ipv6Addr;

const USUAL_SERVER: &str = "localhost";
const USUAL_PORT: &str = "2375";

pub fn read(server: &str) -> Option<String> {
    let server = server.strip_suffix('/').unwrap_or(server);
    let (name, port) = split_port(server)?;
    let name = if name.is_empty() { USUAL_SERVER } else { name };
    let port = if port.is_empty() { USUAL_PORT } else { port };
    let is_usable = is_server_name(name) && port.parse::<u16>().is_ok_and(|port| port > 0);
    is_usable.then(|| format!("{name}:{port}"))
}

pub fn split_port(server: &str) -> Option<(&str, &str)> {
    let end_of_name = match server.rfind(']') {
        Some(bracket) => bracket + 1,
        None => server.find(':').unwrap_or(server.len()),
    };
    let (name, rest) = server.split_at(end_of_name);
    if rest.is_empty() {
        return Some((name, ""));
    }
    rest.strip_prefix(':').map(|port| (name, port))
}

pub fn is_server_name(name: &str) -> bool {
    if let Some(inside) = name.strip_prefix('[') {
        let address = inside.strip_suffix(']').unwrap_or_default();
        return address.parse::<Ipv6Addr>().is_ok();
    }
    let is_accepted =
        |character: char| character.is_ascii_alphanumeric() || matches!(character, '-' | '.' | '_');
    !name.is_empty() && !name.starts_with('-') && name.chars().all(is_accepted)
}
