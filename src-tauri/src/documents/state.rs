//! The state of a document and of its text, as the archive stores them and the window reads them. Each crosses the
//! border as the code it is stored as: `serde` writes each case in lower case, which is the code.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Where a document stands in the intake. The archive stores open, filed and waiting; held is a waiting document the
/// owner set aside, which the list reads from the owner's value "hold".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum DocumentState {
    /// Not checked yet.
    Open,
    Filed,
    Waiting,
    Held,
}

impl DocumentState {
    const ALL: [Self; 4] = [Self::Open, Self::Filed, Self::Waiting, Self::Held];

    pub fn code(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Filed => "filed",
            Self::Waiting => "waiting",
            Self::Held => "held",
        }
    }

    /// A state this version does not know is read as not checked yet, as the words and the marks of a state read it.
    pub fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|known| known.code() == code)
            .unwrap_or(Self::Open)
    }
}

/// What the intake found in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum TextState {
    Text,
    /// A PDF without text, read as an image.
    Scan,
    Image,
    /// A CSV export of a bank.
    Table,
    Mail,
}

impl TextState {
    const ALL: [Self; 5] = [Self::Text, Self::Scan, Self::Image, Self::Table, Self::Mail];

    pub fn code(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Scan => "scan",
            Self::Image => "image",
            Self::Table => "table",
            Self::Mail => "mail",
        }
    }

    /// None for a state this version does not know, which the window says as a text not read yet.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.code() == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_crosses_the_border_as_the_code_it_is_stored_as() {
        for (state, code) in DocumentState::ALL
            .into_iter()
            .zip(["open", "filed", "waiting", "held"])
        {
            assert_eq!(state.code(), code);
            assert_eq!(serde_json::to_value(state).unwrap(), code);
            assert_eq!(DocumentState::from_code(code), state);
        }
    }

    #[test]
    fn a_state_this_version_does_not_know_is_read_as_not_checked_yet() {
        assert_eq!(DocumentState::from_code("failed"), DocumentState::Open);
    }

    #[test]
    fn the_state_of_a_text_crosses_the_border_as_the_code_it_is_stored_as() {
        for (state, code) in TextState::ALL
            .into_iter()
            .zip(["text", "scan", "image", "table", "mail"])
        {
            assert_eq!(state.code(), code);
            assert_eq!(serde_json::to_value(state).unwrap(), code);
            assert_eq!(TextState::from_code(code), Some(state));
        }
    }

    #[test]
    fn the_state_of_a_text_this_version_does_not_know_is_none() {
        assert_eq!(TextState::from_code("something new"), None);
    }
}
