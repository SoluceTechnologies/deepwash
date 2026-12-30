use crate::providers::docker::EndpointError;
use crate::providers::docker::address::{Address, socket};

const DEFAULT: &str = if cfg!(windows) {
    "npipe:////./pipe/default"
} else {
    "unix:///default/engine.sock"
};

fn read(host: &str) -> Result<Address, EndpointError> {
    Address::read(host, DEFAULT)
}

fn is_local(host: &str) -> bool {
    read(host).unwrap().is_local()
}

#[test]
fn unix_socket_and_named_pipe_are_local() {
    #[cfg(unix)]
    assert!(is_local("unix:///var/run/docker.sock"));
    for host in [
        "npipe:////./pipe/docker_engine",
        r"npipe://\\.\pipe\docker_engine",
        "npipe:////./pipe/folder/engine",
    ] {
        assert!(is_local(host), "{host}");
    }
}

#[test]
fn tcp_loopback_is_remote() {
    for host in [
        "tcp://127.0.0.1:2375",
        "tcp://localhost:2375",
        "tcp://[::1]:2375",
        "tcp://",
    ] {
        assert!(!is_local(host), "{host}");
    }
}

#[test]
fn ssh_is_remote() {
    for host in ["ssh://localhost", "ssh://me@build.example:2222"] {
        assert!(!is_local(host), "{host}");
    }
}

#[test]
fn a_pipe_of_another_computer_is_remote() {
    for host in [
        "npipe:////server/pipe/docker_engine",
        r"npipe://\\server\pipe\docker_engine",
        "npipe:////localhost/pipe/docker_engine",
        "npipe:////?/pipe/docker_engine",
    ] {
        assert!(!is_local(host), "{host}");
    }
}

#[test]
fn an_address_is_completed_like_the_docker_program_does() {
    for (written, complete) in [
        ("", DEFAULT),
        ("  ", DEFAULT),
        ("unix://", DEFAULT),
        (" npipe:////./pipe/a ", "npipe:////./pipe/a"),
        ("tcp://", "tcp://localhost:2375"),
        ("tcp://build.example", "tcp://build.example:2375"),
        ("tcp://:4000", "tcp://localhost:4000"),
        ("tcp://[fe80::1]", "tcp://[fe80::1]:2375"),
        ("tcp://[fe80::1]:", "tcp://[fe80::1]:2375"),
        ("tcp://[fe80::1]:4000/", "tcp://[fe80::1]:4000"),
        (r"npipe://\\.\pipe\engine", "npipe:////./pipe/engine"),
        ("ssh://me@build.example:22/", "ssh://me@build.example:22"),
    ] {
        assert_eq!(read(written).unwrap().to_string(), complete, "{written}");
    }
}

#[test]
fn an_address_that_would_be_understood_differently_is_refused() {
    for host in [
        "foo",
        "build.example",
        "127.0.0.1:2375",
        "/run/engine.sock",
        "unix://run/engine.sock",
        "unix:///run/tcp://a",
        "npipe:////./pipe/",
        "npipe:////./pipe/../file",
        "npipe://engine",
        "http://build.example",
        "fd://3",
        "tcp://build.example:2375/other/engine",
        "tcp://build.example:port",
        "tcp://build.example:0",
        "tcp://fe80::1",
        "tcp://me@build.example",
        "tcp://build.example?a=b",
        "tcp://build example",
        "ssh://build.example/run/engine.sock",
        "ssh://me:password@build.example",
        "ssh://",
        "ssh://me@",
    ] {
        assert!(
            matches!(read(host), Err(EndpointError::InvalidAddress { .. })),
            "{host}"
        );
    }
}

#[test]
fn an_ssh_address_cannot_carry_an_option() {
    for host in [
        "ssh://-oProxyCommand=touch",
        "ssh://-oProxyCommand=touch%20a",
        "ssh://-l@build.example",
        "ssh://me@-build.example",
        "ssh://[-build.example]",
        "ssh://build.example;touch",
        "ssh://$(touch)@build.example",
    ] {
        assert!(
            matches!(read(host), Err(EndpointError::InvalidAddress { .. })),
            "{host}"
        );
    }
}

#[test]
fn a_socket_behind_two_separators_is_refused() {
    for host in [
        "unix:////prod/share/docker.sock",
        r"unix://\\prod\share\docker.sock",
        r"unix:///\prod\share\docker.sock",
        r"unix://\\?\UNC\prod\share\docker.sock",
    ] {
        assert!(
            matches!(read(host), Err(EndpointError::InvalidAddress { .. })),
            "{host}"
        );
    }
}

#[test]
fn a_unix_socket_is_refused_where_it_would_be_a_windows_path() {
    let path = "/var/run/docker.sock";
    assert_eq!(socket::read(path, true).as_deref(), Some(path));
    assert_eq!(socket::read(path, false), None);
    assert_eq!(read(&format!("unix://{path}")).is_ok(), cfg!(unix));
}
