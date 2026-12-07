//! A page of a document as an image, and the text of a mail kept as its text.

use std::sync::{Arc, Mutex};

use tauri::State;

use crate::archive::Opened;
use crate::commands::{CommandError, with_archive};
use crate::documents;
use crate::previews;

const NO_MAIL: &str = "Diese Mail gibt es nicht.";

const NO_PAGE: &str = "Das Dokument oder die Seite gibt es nicht.";

/// The text of a mail kept as its text, for the preview: its head and text, without the mark.
#[tauri::command(async)]
#[specta::specta]
pub fn mail_text(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
) -> Result<String, CommandError> {
    let original = with_archive(&archive, |ready| {
        let root = documents::archive_root(ready.path());
        match documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(|_| CommandError::internal())?
        {
            Some((path, documents::FileType::Mail)) => Ok(path),
            _ => Err(CommandError::not_found(NO_MAIL)),
        }
    })?;
    let bytes = std::fs::read(original).map_err(|_| CommandError::not_found(NO_MAIL))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.lines().skip(1).collect::<Vec<_>>().join("\n"))
}

/// A page of a document as an image for the window: the path of the cached PNG for the asset protocol, or a data URL
/// when the cache could not be written. The width is rounded up to one of `previews::WIDTHS` (160 to 2560 px).
#[tauri::command(async)]
#[specta::specta]
pub fn page_image(
    archive: State<'_, Arc<Mutex<Opened>>>,
    document: u32,
    page: u32,
    width: u32,
) -> Result<String, CommandError> {
    use base64::Engine;
    let (original, file_type, cache) = with_archive(&archive, |ready| {
        let root = documents::archive_root(ready.path());
        let stored = documents::stored_of(ready.connection(), &root, i64::from(document))
            .map_err(|_| CommandError::internal())?
            .ok_or_else(|| CommandError::not_found(NO_PAGE))?;
        Ok((stored.0, stored.1, previews::folder_of(ready.path())))
    })?;
    let asked = previews::AskedPage {
        original: &original,
        page,
        width,
    };
    let png = previews::page_png(&cache, asked, file_type, crate::pdf::engine().ok())
        .map_err(|_| CommandError::not_found(NO_PAGE))?;
    // The window loads the cached file through the asset protocol, so no image travels as base64 inside JSON.
    // Only a page whose cache could not be written comes as data.
    match previews::cached_path(&cache, asked).filter(|path| path.is_file()) {
        Some(path) => Ok(path.to_string_lossy().into_owned()),
        None => Ok(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        )),
    }
}
