use super::{OwnerTools, RightsError};

impl OwnerTools {
    pub fn ask_for_administrator_rights(&mut self) -> Result<(), RightsError> {
        if self.is_administrator {
            return Ok(());
        }
        let asked = self.ask_sudo();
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
    fn ask_sudo(&self) -> Result<(), RightsError> {
        use std::os::unix::process::ExitStatusExt;
        use std::process::{Command, Stdio};

        const VARIABLES_OF_A_TERMINAL: [&str; 1] = ["TERM"];
        const CTRL_C: i32 = rustix::process::Signal::INT.as_raw();
        let sudo = self.find_sudo().ok_or(RightsError::NoSudo)?;
        let mut asking = Command::new(sudo);
        super::environment::clear_environment(
            &mut asking,
            &self.system_programs.write_search_path(),
            &VARIABLES_OF_A_TERMINAL,
        );
        let answer = asking.arg("-v").stdout(Stdio::null()).status();
        match answer {
            Ok(status) if status.success() => Ok(()),
            Ok(status) if status.signal() == Some(CTRL_C) => Err(RightsError::Interrupted),
            Ok(_) => Err(RightsError::Refused),
            Err(error) => Err(RightsError::NotStarted(error.to_string())),
        }
    }

    #[cfg(windows)]
    #[allow(clippy::unused_self, reason = "sudo is asked on the other systems")]
    fn ask_sudo(&self) -> Result<(), RightsError> {
        Err(RightsError::NoSudo)
    }
}
