//! The error every command answers with: its kind and a German sentence for the owner.

use serde::Serialize;
use specta::Type;

pub(crate) const NO_DOCUMENT: &str = "Das Dokument gibt es nicht.";

/// What a command answers when everything already stood as it was asked to make it. The window knows the sentence,
/// so it shows it as a notice and not as a failure.
pub const NOTHING_CHANGED: &str = "Es hat sich nichts geändert, es stand schon so.";

/// For a command that takes a document or a booking and was given both or neither.
pub(crate) const ONE_OF_THE_TWO: &str =
    "Es muss genau ein Dokument oder eine Buchung genannt sein.";

/// It never carries the text of a library, which could quote a document.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
pub struct CommandError {
    pub kind: ErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    /// A fault of the app itself. Restarting it is the owner's way out.
    Internal,
    ArchiveNotReady,
    NotFound,
    /// The owner's answer was not taken, the message says why.
    Refused,
    /// Nothing was changed: it already stood so.
    Unchanged,
}

impl CommandError {
    pub(crate) fn refused(message: String) -> Self {
        Self {
            kind: ErrorKind::Refused,
            message,
        }
    }

    /// Logged with the place in the command that met it.
    #[track_caller]
    pub(crate) fn internal() -> Self {
        crate::log::problem_of("Ein Befehl des Fensters schlug fehl", "intern");
        Self {
            kind: ErrorKind::Internal,
            message: "Ein interner Fehler ist aufgetreten. Bitte starte Finanzarchiv neu.".into(),
        }
    }

    /// `message` says what the command did not find, in German.
    #[track_caller]
    pub(crate) fn not_found(message: &str) -> Self {
        crate::log::problem_of("Ein Befehl des Fensters fand nichts", "nicht gefunden");
        Self {
            kind: ErrorKind::NotFound,
            message: message.into(),
        }
    }

    pub(crate) fn unchanged() -> Self {
        Self {
            kind: ErrorKind::Unchanged,
            message: NOTHING_CHANGED.into(),
        }
    }

    pub(crate) fn archive_not_ready() -> Self {
        Self {
            kind: ErrorKind::ArchiveNotReady,
            message: "Das Archiv ist nicht bereit.".into(),
        }
    }
}

/// An id of the archive as the window's number. One out of its range is a fault of the app.
#[track_caller]
pub(crate) fn id32(id: i64) -> Result<u32, CommandError> {
    u32::try_from(id).or_internal()
}

/// Whole cents as the window's number, refused above the limit of `i32` rather than cut.
#[track_caller]
pub(crate) fn cents32(cents: i64) -> Result<i32, CommandError> {
    i32::try_from(cents).or_internal()
}

/// A failure the window can do nothing about, a failed query of the archive first of all: a fault of the app. Each
/// helper here is `track_caller`, so the log names the line of the command that met it. Passed by its name, as in
/// `.map(id32)`, it would name a line of the standard library instead, so it is called.
pub(crate) trait OrInternal<T> {
    #[track_caller]
    fn or_internal(self) -> Result<T, CommandError>;
}

impl<T, E> OrInternal<T> for Result<T, E> {
    #[track_caller]
    fn or_internal(self) -> Result<T, CommandError> {
        match self {
            Ok(value) => Ok(value),
            Err(_) => Err(CommandError::internal()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_that_is_not_ready_names_no_import() {
        let error = CommandError::archive_not_ready();
        assert_eq!(error.kind, ErrorKind::ArchiveNotReady);
        assert!(!error.message.contains("import"), "{}", error.message);
    }

    #[test]
    fn an_error_says_its_kind_and_a_german_sentence() {
        let json = serde_json::to_value(CommandError::internal()).unwrap();
        assert_eq!(json["kind"], "internal");
        assert!(
            json["message"]
                .as_str()
                .unwrap()
                .contains("Finanzarchiv neu")
        );
    }
}
