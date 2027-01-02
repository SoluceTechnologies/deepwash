use super::Gate;
use super::environment::{Environment, read_system_environment};
use crate::config::Loaded;
use crate::platform::Dirs;

impl Gate {
    pub(crate) fn for_the_administrator() -> Result<Self, String> {
        let dirs = Dirs::of_the_account().map_err(|error| error.to_string())?;
        let environment = Environment {
            sandbox: None,
            variables: &|_| None,
            ..read_system_environment()
        };
        Self::build(&dirs, &Loaded::default(), environment).map_err(|error| error.to_string())
    }
}
