use crate::model::DockerKind;
use crate::providers::docker::Endpoint;
use crate::sanitize::escape_for_shells;

pub fn identify(kind: DockerKind, object: &str, engine: &Endpoint) -> String {
    let kind = kind.name();
    let object = escape_for_shells(object);
    let engine = escape_for_shells(&engine.name);
    format!("{kind}:{object}@{engine}")
}

pub fn name_group(section: &str, engine: &Endpoint) -> String {
    format!("{section} ({})", engine.name)
}
