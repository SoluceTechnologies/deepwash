use super::{OwnerTools, RightsError};

impl OwnerTools {
    pub fn ask_for_administrator_rights(
        &mut self,
        must_stop: &dyn Fn() -> bool,
    ) -> Result<(), RightsError> {
        if self.is_administrator {
            return Ok(());
        }
        let asked = self.ask_sudo(must_stop);
        if let Err(error) = &asked {
            self.refused_rights = Some(error.to_string());
        }
        asked
    }

    #[cfg(unix)]
    #[allow(
        clippy::disallowed_methods,
        reason = "starts the sudo of the system, which asks for the password itself and changes nothing"
    )]
    fn ask_sudo(&self, must_stop: &dyn Fn() -> bool) -> Result<(), RightsError> {
        use std::env;
        use std::io;
        use std::os::unix::process::ExitStatusExt;
        use std::process::{Command, Stdio};
        use std::thread;
        use std::time::Duration;

        use super::environment::Environment;

        const TYPE_OF_THE_TERMINAL: &str = "TERM";
        const CTRL_C: i32 = rustix::process::Signal::INT.as_raw();
        const PAUSE_BETWEEN_CHECKS: Duration = Duration::from_millis(10);
        let fail = |error: io::Error| RightsError::NotStarted(error.to_string());
        let sudo = self.find_sudo().ok_or(RightsError::NoSudo)?;
        let mut asking = Command::new(sudo);
        let search_path = self.system_programs.write_search_path();
        let mut environment = Environment::of_sudo(search_path);
        if let Some(terminal) = env::var_os(TYPE_OF_THE_TERMINAL) {
            environment.add(TYPE_OF_THE_TERMINAL, terminal);
        }
        environment.replace_that_of(&mut asking);
        let asking = asking.arg("-v").stdout(Stdio::null());
        let mut asking = asking.spawn().map_err(fail)?;
        loop {
            if must_stop() {
                let _ = asking.kill();
                return Err(RightsError::Interrupted);
            }
            match asking.try_wait().map_err(fail)? {
                Some(status) if status.success() => return Ok(()),
                Some(status) if status.signal() == Some(CTRL_C) => {
                    return Err(RightsError::Interrupted);
                }
                Some(_) => return Err(RightsError::Refused),
                None => thread::sleep(PAUSE_BETWEEN_CHECKS),
            }
        }
    }

    #[cfg(windows)]
    #[allow(clippy::unused_self, reason = "sudo is asked on the other systems")]
    fn ask_sudo(&self, _must_stop: &dyn Fn() -> bool) -> Result<(), RightsError> {
        Err(RightsError::NoSudo)
    }
}
