use std::process::ExitCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Success,
    SomeFailed,
    BadUsage,
    Refused,
    Unavailable,
    Cancelled,
}

impl Exit {
    pub fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::SomeFailed => 1,
            Self::BadUsage => 2,
            Self::Refused => 3,
            Self::Unavailable => 4,
            Self::Cancelled => 130,
        }
    }
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        Self::from(exit.code())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub exit: Exit,
    pub message: String,
}

impl Failure {
    pub fn new(exit: Exit, message: impl ToString) -> Self {
        Self {
            exit,
            message: message.to_string(),
        }
    }

    pub fn usage(message: impl ToString) -> Self {
        Self::new(Exit::BadUsage, message)
    }

    pub fn refused(message: impl ToString) -> Self {
        Self::new(Exit::Refused, message)
    }
}
