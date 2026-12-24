use super::SCHEME_END;

pub fn read(path: &str) -> Option<String> {
    let is_full_path = path.starts_with('/') || std::path::Path::new(path).is_absolute();
    (is_full_path && !path.contains(SCHEME_END)).then(|| path.into())
}
