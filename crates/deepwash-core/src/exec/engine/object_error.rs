use super::EngineError;
use crate::safety::Refusal;
use crate::sanitize::clean_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhatIsLeft {
    TheImage,
    NotKnown,
}

#[derive(Debug, thiserror::Error)]
pub enum ObjectError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    NotRemoved(#[from] EngineError),
    #[error(
        "{}. Something may still use it, or it may have another name. Scan again to see what is left",
        describe_what_was_lost(.removed, *.what_is_left)
    )]
    OnlyNamesRemoved {
        removed: Vec<String>,
        what_is_left: WhatIsLeft,
    },
    #[error(
        "the names {} of the image were removed, {}, because the removal stopped at its name '{}': {cause}. Scan again to see what is left",
        list_names(.removed),
        describe_what_is_left(.cause),
        clean_text(.reference.as_ref())
    )]
    PartlyRemoved {
        removed: Vec<String>,
        reference: String,
        cause: Box<ObjectError>,
    },
}

impl ObjectError {
    pub fn after_removing(label: &str, error: EngineError) -> Self {
        match error {
            EngineError::NotFound => Refusal::EngineObjectGone {
                label: label.into(),
            }
            .into(),
            other => other.into(),
        }
    }
}

fn describe_what_was_lost(removed: &[String], what_is_left: WhatIsLeft) -> String {
    let left = what_is_left.describe();
    if removed.is_empty() {
        return format!("the image may only have lost a digest that named it, {left}");
    }
    let names = list_names(removed);
    format!("the names {names} of the image were removed, {left}")
}

fn describe_what_is_left(cause: &ObjectError) -> &'static str {
    match cause {
        ObjectError::NotRemoved(error) if !error.may_have_removed_something() => {
            WhatIsLeft::TheImage.describe()
        }
        _ => WhatIsLeft::NotKnown.describe(),
    }
}

impl WhatIsLeft {
    fn describe(self) -> &'static str {
        match self {
            Self::TheImage => "but the image itself is still there",
            Self::NotKnown => "and it is not known whether the image itself is still there",
        }
    }
}

fn list_names(names: &[String]) -> String {
    let names = names.iter();
    let quoted = names.map(|name| format!("'{}'", clean_text(name.as_ref())));
    quoted.collect::<Vec<_>>().join(", ")
}
