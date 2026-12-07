//! What the dialog of the system gives back when the owner picks a folder or names a file.

use std::path::PathBuf;

use tauri_plugin_dialog::FilePath;

use super::CommandError;

/// The path the owner picked, `None` where the dialog was cancelled. A pick that names no path of this machine, as an
/// address of another device, is refused.
pub(crate) fn picked_path(picked: Option<FilePath>) -> Result<Option<PathBuf>, CommandError> {
    picked
        .map(|picked| {
            picked.into_path().map_err(|_| {
                CommandError::refused(
                    "Dieser Ort lässt sich nicht verwenden. Bitte einen Ort auf diesem Rechner wählen.".into(),
                )
            })
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_whose_path_cannot_be_used_is_refused_and_not_cancelled() {
        let picked = FilePath::Url("content://beispiel/ordner".parse().unwrap());
        let error = picked_path(Some(picked)).unwrap_err();
        assert_eq!(error.kind, crate::commands::ErrorKind::Refused);
        assert_eq!(picked_path(None), Ok(None));
    }
}
