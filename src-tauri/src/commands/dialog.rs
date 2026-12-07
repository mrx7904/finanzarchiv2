//! What the dialog of the system gives back when the owner picks a folder or names a file.

use std::path::PathBuf;

use tauri_plugin_dialog::FilePath;

use super::CommandError;

/// The path the owner picked, `None` where the dialog was cancelled.
pub(crate) fn picked_path(picked: Option<FilePath>) -> Result<Option<PathBuf>, CommandError> {
    Ok(picked.and_then(|picked| picked.into_path().ok()))
}
