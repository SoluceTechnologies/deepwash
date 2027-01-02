use super::address::Address;
use super::certificates::Certificates;
use super::contexts::{find_context, read_current_context};
use super::endpoint::Access;
use super::error::DEFAULT_CONTEXT;
use super::podman;
use super::same_place::{find_place, is_present};
use super::standard_sockets::StandardSocket;
use super::{DockerEnv, Endpoint, EndpointError, EndpointRequest};

pub fn resolve(
    request: &EndpointRequest,
    environment: &DockerEnv,
) -> Result<Vec<Endpoint>, EndpointError> {
    match (&request.context, &request.host) {
        (Some(_), Some(_)) => Err(EndpointError::ContextAndHost),
        (None, Some(host)) => Ok(vec![describe_named_host(host, environment)?]),
        (Some(name), None) if name == DEFAULT_CONTEXT => {
            Ok(vec![refuse_remote(describe_default(environment)?)?])
        }
        (Some(name), None) => Ok(vec![describe_context(name, environment)?]),
        (None, None) => list_unnamed(environment),
    }
}

fn list_unnamed(environment: &DockerEnv) -> Result<Vec<Endpoint>, EndpointError> {
    let current = refuse_remote(find_current(environment)?)?;
    let was_chosen = environment.host.is_some() || current.name != DEFAULT_CONTEXT;
    let mut endpoints = Vec::new();
    if was_chosen || is_present(&current.access.address) {
        endpoints.push(current);
    }
    for socket in &environment.standard_sockets {
        add_standard_socket(&mut endpoints, socket, environment);
    }
    if endpoints.is_empty() {
        return Err(EndpointError::NoneFound);
    }
    Ok(endpoints)
}

fn find_current(environment: &DockerEnv) -> Result<Endpoint, EndpointError> {
    if environment.host.is_some() {
        return describe_default(environment);
    }
    let name = match (&environment.context, &environment.settings_folder) {
        (Some(name), _) => Some(name.clone()),
        (None, Some(settings)) => read_current_context(settings)?,
        (None, None) => None,
    };
    match name {
        Some(name) if name != DEFAULT_CONTEXT => describe_context(&name, environment),
        _ => describe_default(environment),
    }
}

fn add_standard_socket(
    endpoints: &mut Vec<Endpoint>,
    socket: &StandardSocket,
    environment: &DockerEnv,
) {
    let Ok(mut endpoint) = describe_host(socket.name, &socket.host, environment) else {
        return;
    };
    let place = find_place(&endpoint.access.address);
    let is_known = |known: &Endpoint| find_place(&known.access.address) == place;
    if !is_present(&endpoint.access.address) || endpoints.iter().any(is_known) {
        return;
    }
    endpoint.kind = socket.kind;
    if endpoints.iter().any(|known| known.name == endpoint.name) {
        endpoint.name.clone_from(&endpoint.host);
    }
    endpoints.push(endpoint);
}

fn describe_named_host(host: &str, environment: &DockerEnv) -> Result<Endpoint, EndpointError> {
    if host.trim().is_empty() {
        return Err(EndpointError::InvalidAddress {
            host: host.into(),
            is_from_the_variable: false,
        });
    }
    let mut endpoint = describe_host(host, host, environment)?;
    endpoint.name.clone_from(&endpoint.host);
    add_environment_certificates(&mut endpoint, environment)?;
    Ok(endpoint)
}

fn describe_default(environment: &DockerEnv) -> Result<Endpoint, EndpointError> {
    let host = environment.host.as_deref().unwrap_or_default();
    let mut endpoint =
        describe_host(DEFAULT_CONTEXT, host, environment).map_err(name_the_variable)?;
    add_environment_certificates(&mut endpoint, environment)?;
    Ok(endpoint)
}

fn name_the_variable(error: EndpointError) -> EndpointError {
    match error {
        EndpointError::InvalidAddress { host, .. } => EndpointError::InvalidAddress {
            host,
            is_from_the_variable: true,
        },
        other => other,
    }
}

fn describe_context(name: &str, environment: &DockerEnv) -> Result<Endpoint, EndpointError> {
    let context = find_context(environment.settings_folder.as_deref(), name)?;
    let mut endpoint = describe_host(name, &context.host, environment)?;
    if let Address::Tcp(_) = endpoint.access.address {
        if context.skips_server_check {
            return Err(EndpointError::UnusableContext {
                name: name.into(),
                reason: "it does not check the certificate of the server. Create it again without skip-tls-verify",
            });
        }
        endpoint.access.certificates = context.certificates;
    }
    Ok(endpoint)
}

fn describe_host(
    name: &str,
    host: &str,
    environment: &DockerEnv,
) -> Result<Endpoint, EndpointError> {
    let address = Address::read(host, &environment.default_host)?;
    Ok(Endpoint {
        name: name.into(),
        host: address.to_string(),
        kind: podman::guess_kind(&address),
        local: address.is_local(),
        access: Access {
            address,
            certificates: None,
        },
    })
}

fn add_environment_certificates(
    endpoint: &mut Endpoint,
    environment: &DockerEnv,
) -> Result<(), EndpointError> {
    let is_tcp = matches!(endpoint.access.address, Address::Tcp(_));
    if !is_tcp || !environment.uses_tls {
        return Ok(());
    }
    let folder = environment.certificate_folder.as_deref();
    let folder = folder.ok_or(EndpointError::NoCertificateFolder)?;
    endpoint.access.certificates = Some(Certificates::inside(folder));
    Ok(())
}

fn refuse_remote(endpoint: Endpoint) -> Result<Endpoint, EndpointError> {
    if endpoint.local {
        return Ok(endpoint);
    }
    Err(EndpointError::RemoteNotNamed {
        name: endpoint.name,
        host: endpoint.host,
    })
}
