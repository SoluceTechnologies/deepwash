mod pipe;
pub mod socket;
mod ssh;
mod tcp;

use std::fmt::{self, Display, Formatter};

pub use pipe::name_of_pipe;

use super::EndpointError;

const SCHEME_END: &str = "://";
const EMPTY_LOCAL_ADDRESSES: [&str; 3] = ["", "unix://", "npipe://"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    Socket(String),
    Pipe(String),
    Tcp(String),
    Ssh(String),
}

impl Address {
    pub fn read(host: &str, default_host: &str) -> Result<Self, EndpointError> {
        let trimmed = host.trim();
        let completed = if EMPTY_LOCAL_ADDRESSES.contains(&trimmed) {
            default_host
        } else {
            trimmed
        };
        let read = match completed.split_once(SCHEME_END) {
            None => None,
            Some((scheme, place)) => Self::read_place(scheme, place),
        };
        read.ok_or_else(|| EndpointError::InvalidAddress {
            host: host.into(),
            is_from_the_variable: false,
        })
    }

    fn read_place(scheme: &str, place: &str) -> Option<Self> {
        match scheme {
            "unix" => socket::read(place, cfg!(unix)).map(Self::Socket),
            "npipe" => pipe::read(place).map(Self::Pipe),
            "tcp" => tcp::read(place).map(Self::Tcp),
            "ssh" => ssh::read(place).map(Self::Ssh),
            _ => None,
        }
    }

    pub fn is_local(&self) -> bool {
        match self {
            Self::Socket(_) => true,
            Self::Pipe(pipe) => name_of_pipe(pipe).is_some(),
            Self::Tcp(_) | Self::Ssh(_) => false,
        }
    }
}

impl Display for Address {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        match self {
            Self::Socket(path) => write!(formatter, "unix://{path}"),
            Self::Pipe(path) => write!(formatter, "npipe://{path}"),
            Self::Tcp(server) => write!(formatter, "tcp://{server}"),
            Self::Ssh(server) => write!(formatter, "ssh://{server}"),
        }
    }
}
