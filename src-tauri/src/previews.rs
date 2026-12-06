//! Page images for the window, rendered once and kept in `Vorschau/` beside the archive.
//! A cached image is named by the hash of its original, so it is never stale.

use std::fs;
use std::path::{Path, PathBuf};

use crate::documents::FileType;
use crate::pages::{self, PageError};
use crate::pdf::Pdfium;

pub const FOLDER: &str = "Vorschau";
/// The widths a page is rendered at, in pixels, so 200 % of a wide column stays sharp. A width that
/// is asked is rounded up to the next, so the cache stays small.
pub const WIDTHS: [u32; 5] = [160, 640, 1280, 1920, 2560];

/// One page of an original as the window asks for it. `page` counts from 1, `width` is in pixels.
#[derive(Debug, Clone, Copy)]
pub struct AskedPage<'a> {
    pub original: &'a Path,
    pub page: u32,
    pub width: u32,
}

pub fn folder_of(database: &Path) -> PathBuf {
    database
        .parent()
        .map_or_else(|| PathBuf::from(FOLDER), |dir| dir.join(FOLDER))
}

pub fn snap_width(width: u32) -> u32 {
    WIDTHS
        .into_iter()
        .find(|candidate| *candidate >= width)
        .unwrap_or(WIDTHS[WIDTHS.len() - 1])
}

/// Where the page is kept in the cache, rendered or not. `None` for an original without a name.
pub fn cached_path(cache: &Path, asked: AskedPage) -> Option<PathBuf> {
    let hash = asked.original.file_stem().and_then(|stem| stem.to_str())?;
    let width = snap_width(asked.width);
    Some(cache.join(format!("{hash}-{}-{width}.png", asked.page)))
}

/// The page as a PNG, from the cache or rendered and then cached.
pub fn page_png(
    cache: &Path,
    asked: AskedPage,
    file_type: FileType,
    pdfium: Option<&Pdfium>,
) -> Result<Vec<u8>, PageError> {
    let cached = cached_path(cache, asked).ok_or(PageError::Unreadable)?;
    if let Ok(bytes) = fs::read(&cached) {
        return Ok(bytes);
    }
    let rendered_width = snap_width(asked.width);
    let bytes = fs::read(asked.original).map_err(|_| PageError::Unreadable)?;
    let png = match file_type {
        FileType::Pdf => pages::render_pdf_page(
            pdfium.ok_or(PageError::Unreadable)?,
            &bytes,
            asked.page,
            rendered_width,
        )?,
        _ if asked.page == 1 => pages::render_image(&bytes, rendered_width)?,
        _ => return Err(PageError::NoSuchPage),
    };
    // A cache that cannot be written costs time, never the image.
    if fs::create_dir_all(cache).is_ok() {
        let partial = cached.with_extension("part");
        if fs::write(&partial, &png).is_ok() {
            let _ = fs::rename(&partial, &cached);
        }
    }
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn a_width_is_rounded_up_to_one_of_five() {
        assert_eq!(snap_width(1), 160);
        assert_eq!(snap_width(160), 160);
        assert_eq!(snap_width(161), 640);
        assert_eq!(snap_width(1300), 1920);
        assert_eq!(snap_width(5000), 2560);
    }

    #[test]
    fn a_page_is_rendered_once_and_then_read_from_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir
            .path()
            .join("ab")
            .join(format!("{}.pdf", "ab".repeat(32)));
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        fs::write(&original, testing::pdf(&["Rechnung"])).unwrap();
        let cache = dir.path().join(FOLDER);
        let asked = AskedPage {
            original: &original,
            page: 1,
            width: 150,
        };
        let first = page_png(&cache, asked, FileType::Pdf, Some(testing::pdfium())).unwrap();
        assert!(
            cache
                .join(format!("{}-1-160.png", "ab".repeat(32)))
                .exists()
        );
        fs::remove_file(&original).unwrap();
        let again = page_png(&cache, asked, FileType::Pdf, Some(testing::pdfium())).unwrap();
        assert_eq!(
            first, again,
            "the second call reads the cache, the original is gone"
        );
    }

    #[test]
    fn an_image_has_one_page() {
        let dir = tempfile::tempdir().unwrap();
        let png =
            pages::render_pdf_page(testing::pdfium(), &testing::pdf(&["Foto"]), 1, 300).unwrap();
        let original = dir.path().join(format!("{}.png", "cd".repeat(32)));
        fs::write(&original, png).unwrap();
        let cache = dir.path().join(FOLDER);
        let first = AskedPage {
            original: &original,
            page: 1,
            width: 160,
        };
        assert!(page_png(&cache, first, FileType::Png, None).is_ok());
        assert_eq!(
            page_png(&cache, AskedPage { page: 2, ..first }, FileType::Png, None),
            Err(PageError::NoSuchPage)
        );
    }
}
