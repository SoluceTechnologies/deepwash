use super::SCHEME_END;

const SEPARATORS: [char; 2] = ['/', '\\'];

pub fn read(path: &str, system_has_sockets: bool) -> Option<String> {
    let below_root = path.strip_prefix('/')?;
    let may_name_a_server = below_root.starts_with(SEPARATORS);
    let is_usable = system_has_sockets && !may_name_a_server && !path.contains(SCHEME_END);
    is_usable.then(|| path.into())
}
