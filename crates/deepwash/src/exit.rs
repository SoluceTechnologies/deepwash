use std::process::ExitCode;

pub const NOT_AVAILABLE: &str = "not available";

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

    fn say_in_short(self) -> &'static str {
        match self {
            Self::Unavailable => NOT_AVAILABLE,
            Self::Refused => "refused",
            Self::Cancelled => "cancelled",
            Self::Success | Self::SomeFailed | Self::BadUsage => "failed",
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
    pub in_short: &'static str,
}

impl Failure {
    pub fn new(exit: Exit, message: impl ToString) -> Self {
        Self {
            exit,
            message: message.to_string(),
            in_short: exit.say_in_short(),
        }
    }

    pub fn say_in_short(self, in_short: &'static str) -> Self {
        Self { in_short, ..self }
    }

    pub fn usage(message: impl ToString) -> Self {
        Self::new(Exit::BadUsage, message)
    }

    pub fn refused(message: impl ToString) -> Self {
        Self::new(Exit::Refused, message)
    }
}
